//! JWT VC Issuer Metadata — the document that replaces `did:web` for this
//! credential type.

use serde_json::{Value, json};

use dpp_crypto::keystore::{KeyBackend, PublicKeyInfo};

/// The well-known path a verifier fetches, from
/// draft-ietf-oauth-sd-jwt-vc-28 clause 4: inserted between the host and path
/// components of the `iss` value.
///
/// Clause 4 asks for an `iss` that is an HTTPS URL with no query or fragment and,
/// in revision 28 but not in revision 19, a path with no dot-segments. This crate
/// does not check the `iss` it is given for any of that.
pub const WELL_KNOWN_PATH: &str = "/.well-known/jwt-vc-issuer";

/// Build the JWT VC Issuer Metadata configuration for this node.
///
/// # Why this exists alongside the DID document
///
/// This crate already publishes a `did:web` document, and that stays: the W3C
/// credential path and the UNTP door both resolve keys through it. SD-JWT VC
/// does not. Clause 2.5 of the profile defines exactly two key-discovery
/// mechanisms — this document, and an inline `x5c` certificate chain — and
/// **names no DID method at all**. A verifier built to the profile will not
/// resolve `did:web`, so a credential that offered only a DID would be
/// unverifiable by a conformant consumer.
///
/// The `x5c` route is the other half of clause 2.5 and is not implemented here:
/// it makes the issuer *the subject of an end-entity certificate*, which is a
/// procurement fact rather than a code one, and the credential would then be
/// making a claim about a certificate holder that nothing in this crate can
/// substantiate.
///
/// # Shape
///
/// Clause 4.2 requires `issuer`, identical to the credential's `iss` claim, plus
/// **exactly one** of `jwks` or `jwks_uri` — "but not both". Keys are embedded
/// by value: a `jwks_uri` would be a second document to serve, a second URL to
/// keep resolving for the life of a passport, and a second thing to get wrong,
/// for no benefit at this key count.
///
/// Archived keys are included and revoked keys are excluded — **including the
/// current one** — exactly as the DID document does it: a credential signed
/// before a rotation must keep verifying, and one signed with a revoked key must
/// stop. Returns `None` when nothing usable is left, rather than an empty key
/// set, which would assert that this issuer signs nothing. It also returns `None`
/// when the current key is not revoked and its recorded public key is not a key
/// of its algorithm: an archived key that is not one is left out, but publishing
/// the archived keys without the current one would hide the fault, so the
/// document fails closed, as the DID document does.
pub fn build_issuer_metadata(store: &dyn KeyBackend, issuer: &str, key_id: &str) -> Option<Value> {
    let current = store.public_key(key_id)?;
    metadata_for_keys(issuer, &current, &store.archived_public_keys(key_id))
}

/// The metadata document for a current key and its archived predecessors.
///
/// Separate from [`build_issuer_metadata`] so both revocation branches can be
/// tested on their own. A store's own calls never leave its *current* key revoked —
/// `revoke_and_rotate` archives the revoked key and issues a fresh one — but a store
/// whose file says so opens: one written before key stores carried an integrity tag,
/// sealed by `KeyStore::open_and_migrate`. The DID document builder leaves the same
/// keys out.
pub(super) fn metadata_for_keys(
    issuer: &str,
    current: &PublicKeyInfo,
    archived: &[PublicKeyInfo],
) -> Option<Value> {
    // 🚨 The current key is filtered on `revoked` too, and it was not.
    //
    // The doc above says revoked keys are excluded; the code excluded them only
    // from the *archived* list, and published whatever `public_key` returned.
    // `revoked` is persisted on the record, so a store opened or migrated with a
    // revoked current key would publish it here — and a verifier trusting this
    // JWKS would go on accepting signatures from the one key an operator has
    // said to stop trusting. That is the exact failure revocation exists to
    // prevent, reached by the metadata document meant to convey it.
    let mut keys: Vec<Value> = Vec::new();
    if !current.revoked {
        keys.push(jwk(current)?);
    }
    keys.extend(archived.iter().filter(|k| !k.revoked).filter_map(jwk));

    // No usable key is not the same as an empty key set. A JWKS with `keys: []`
    // reads as "this issuer signs nothing", which a verifier may cache; absent
    // metadata reads as "ask again". Fail closed by saying nothing.
    if keys.is_empty() {
        return None;
    }

    Some(json!({
        "issuer": issuer,
        "jwks": { "keys": keys },
    }))
}

/// One JWK, carrying the `kid` the Issuer-signed JWT's header names.
///
/// Clause 4.2: *"It is RECOMMENDED that the Issuer-signed JWT contains a `kid`
/// JWT header parameter that can be used to look up the public key in the JWK Set
/// included by value or referenced in the JWT VC Issuer Metadata."*
/// [`super::issue`] writes the key's thumbprint URI as `kid`, and
/// [`PublicKey::published_jwk`] puts the same value in the JWK, or the
/// recommendation is met in name only — a verifier holding two keys would have no
/// way to pick.
///
/// [`PublicKey::published_jwk`]: dpp_crypto::jws::PublicKey::published_jwk
fn jwk(key: &PublicKeyInfo) -> Option<Value> {
    let mut jwk = key.public_key().ok()?.published_jwk();
    // RFC 7517 clause 4.2: these keys verify signatures and nothing else.
    jwk.as_object_mut()?
        .insert("use".to_owned(), Value::String("sig".to_owned()));
    Some(jwk)
}
