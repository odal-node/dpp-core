//! Signing a Status List Token: the other half of
//! [`StatusListToken::verify`](super::StatusListToken::verify), written to the
//! same header and claims it reads (draft-ietf-oauth-status-list-21 section 5.1).

use std::time::Duration;

use serde_json::{Map, Value, json};

use dpp_crypto::keystore::KeyBackend;

use super::TYP;
use super::error::TokenStatusListError;
use super::list::TokenStatusList;

/// What a status issuer says about a Status List Token itself, as opposed to the
/// list it carries: the claims [`sign_status_list_token`] sets beside `status_list`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusListIssuance<'a> {
    /// `sub`: the URI the token is published at. A credential's
    /// [`StatusReference::uri`](super::StatusReference::uri) has to equal it
    /// (section 5.1, and section 8.3 step 4a), so it is the `uri` that
    /// credentials issued against this list carry.
    pub uri: &'a str,
    /// `iat`, in seconds since the epoch: when the token was issued (section 5.1).
    /// Given and not read from a clock, so the same input gives the same token.
    pub issued_at: i64,
    /// `exp`, in seconds since the epoch: when the status issuer considers the token
    /// expired (section 5.1). `None` writes no `exp`. It has to be after
    /// [`Self::issued_at`].
    ///
    /// Recommended by the draft, and a verifier refuses a token from its `exp` on,
    /// so a list that is not republished before then answers nothing.
    pub expires_at: Option<i64>,
    /// `ttl`: the longest a consumer may keep the token before fetching it again
    /// (section 5.1). `None` writes no `ttl`. It has to be more than zero.
    pub ttl: Option<Duration>,
}

/// Sign a Status List Token for `list`, as the compact JWS section 5.1 describes.
///
/// The protected header carries `typ` ([`TYP`]), the key's `alg` and its `kid`. The
/// `kid` is the key's thumbprint URI, taken from the key that signs as
/// [`sd_jwt_vc::issue`](crate::sd_jwt_vc::issue) takes it, so a token and a
/// credential signed by one key name it alike. The claims are `sub`, `iat` and
/// `status_list` (the list's `bits` and its [`encode`](TokenStatusList::encode)d
/// `lst`), and `exp` and `ttl` when `issuance` sets them. Nothing is stamped: no
/// clock is read, and no claim the draft does not name is added.
///
/// The key's algorithm is the key's: Ed25519, P-256, P-384 and P-521 sign, as
/// everywhere else in this crate, and nothing here chooses one.
///
/// The result passes [`StatusListToken::verify`](super::StatusListToken::verify)
/// under the key's [`public_key`](dpp_crypto::keystore::KeyEntry::public_key) while
/// it is before its `exp`. The list always fits
/// [`MAX_DECODED_BYTES`](super::MAX_DECODED_BYTES), because every constructor of
/// [`TokenStatusList`] refuses a larger one, so the token reads back. Publishing it
/// at `issuance.uri` is the caller's.
///
/// # Errors
///
/// [`TokenStatusListError::BadClaim`] for an empty `uri`, which no
/// [`StatusReference`](super::StatusReference) can name, and for a zero `ttl`, which
/// `verify` refuses; [`TokenStatusListError::EmptyValidityWindow`] when `exp` is not
/// after `iat`; [`TokenStatusListError::Compression`] if the list cannot be
/// compressed; and [`TokenStatusListError::Signing`] if the key cannot be loaded or
/// cannot sign, a revoked key included.
pub fn sign_status_list_token(
    store: &dyn KeyBackend,
    key_id: &str,
    list: &TokenStatusList,
    issuance: &StatusListIssuance<'_>,
) -> Result<String, TokenStatusListError> {
    if issuance.uri.is_empty() {
        return Err(TokenStatusListError::BadClaim("sub"));
    }
    if issuance
        .expires_at
        .is_some_and(|expires_at| expires_at <= issuance.issued_at)
    {
        return Err(TokenStatusListError::EmptyValidityWindow);
    }
    if issuance.ttl.is_some_and(|ttl| ttl.is_zero()) {
        return Err(TokenStatusListError::BadClaim("ttl"));
    }

    let mut claims = Map::new();
    claims.insert("sub".to_owned(), Value::String(issuance.uri.to_owned()));
    claims.insert("iat".to_owned(), Value::Number(issuance.issued_at.into()));
    if let Some(expires_at) = issuance.expires_at {
        claims.insert("exp".to_owned(), Value::Number(expires_at.into()));
    }
    if let Some(ttl) = issuance.ttl {
        // Seconds, which may be fractional as RFC 7519 allows of a NumericDate and
        // the reader accepts. The signer writes the payload in RFC 8785 form, which
        // prints a whole number of seconds without a fraction.
        claims.insert("ttl".to_owned(), Value::from(ttl.as_secs_f64()));
    }
    claims.insert(
        "status_list".to_owned(),
        json!({ "bits": list.bits(), "lst": list.encode()? }),
    );

    // The `kid` comes from the key that signs, loaded once, so a rotation cannot come
    // between the two.
    let signing = |e: anyhow::Error| TokenStatusListError::Signing(e.to_string());
    let key = store.load_key(key_id).map_err(signing)?;
    let kid = key.public_key().thumbprint_uri();
    dpp_crypto::jws::sign_typed_with(&key, &Value::Object(claims), &kid, Some(TYP), None)
        .map_err(signing)
}
