//! How issuing or verifying an SD-JWT VC fails.

use chrono::{DateTime, Utc};

use dpp_crypto::sd_jwt::SdJwtError;

use super::TYP;

/// Anything that can go wrong issuing or verifying an SD-JWT VC.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SdJwtVcError {
    /// The payload handed to [`super::issue`] was not a JSON object.
    #[error("payload is not a JSON object")]
    PayloadNotAnObject,
    /// The payload handed to [`super::issue`] has a member SD-JWT reserves, at some
    /// depth. A Verifier would read it as digests or a placeholder and drop it.
    #[error("payload has a member `{name}`, which SD-JWT reserves")]
    ReservedMember {
        /// `_sd`, `_sd_alg` or `...`.
        name: &'static str,
    },
    /// The credential [`super::issue`] was asked for would never verify: its `exp` is
    /// not after its `iat`, or its `nbf` is not before its `exp`.
    #[error("the validity window is empty: exp must be after iat, and nbf before exp")]
    EmptyValidityWindow,
    /// The credential [`super::issue`] was asked for has no `exp` and no status
    /// reference, so nothing short of revoking the Issuer's key could ever end it.
    #[error("the credential has no exp and no status reference, so nothing could end it")]
    Unbounded,
    /// The key store refused to sign.
    #[error("signing failed: {0}")]
    Signing(String),
    /// The Issuer-signed JWT's signature did not verify against the given key.
    #[error("issuer signature did not verify")]
    BadSignature,
    /// The disclosure mechanism rejected the token.
    #[error(transparent)]
    SdJwt(#[from] SdJwtError),
    /// The credential's `aud` does not name the caller, or is not a string or array of strings.
    #[error(transparent)]
    Audience(#[from] crate::jose::JoseError),
    /// `typ` is absent or is not [`TYP`].
    #[error("typ is '{0}', expected '{TYP}'")]
    WrongTyp(String),
    /// A claim clause 2.2.2 requires is missing.
    #[error("required claim '{0}' is absent")]
    MissingClaim(&'static str),
    /// The token carries a Key Binding JWT, and the caller's policy expects none.
    ///
    /// RFC 9901 clause 4: a Verifier that expects an SD-JWT MUST verify that the
    /// last segment is empty.
    #[error("the token carries a Key Binding JWT, and Key Binding was not asked for")]
    UnexpectedKeyBinding,
    /// A claim that clause 2.2.2.3 says MUST NOT be included in Disclosures, or a
    /// sub-claim of one, arrived in a Disclosure.
    #[error("claim '{0}' was selectively disclosed, which clause 2.2.2.3 forbids")]
    DisclosedClaim(&'static str),
    /// `status` is present and is not a reference to a Token Status List: it is not
    /// a JSON object, or its `status_list` is not an object of a non-negative
    /// `idx` and a `uri`.
    ///
    /// Clause 2.2.2.3 registers `status` for that reference, and
    /// draft-ietf-oauth-status-list-21 section 6.2 gives its value. A value that is
    /// not one cannot be read as a status at all, and passing it by would let a
    /// string stand where a status mechanism is expected.
    #[error("claim 'status' is not a reference to a status list")]
    MalformedStatus,
    /// A temporal claim is present but is not a JWT `NumericDate`.
    ///
    /// Refused rather than ignored: ignoring a malformed `exp` would read as an
    /// absent `exp`, which is the *unbounded* case.
    #[error("claim '{0}' is not a NumericDate")]
    MalformedTemporalClaim(&'static str),
    /// `exp` has passed.
    #[error("credential expired at {at}")]
    Expired {
        /// The instant the credential stopped being valid.
        at: DateTime<Utc>,
    },
    /// `nbf` has not been reached.
    #[error("credential is not valid until {from}")]
    NotYetValid {
        /// The instant the credential starts being valid.
        from: DateTime<Utc>,
    },
    /// The credential's `vct` is not the one the verifier expected.
    ///
    /// Checked because a verifier that accepts any `vct` is accepting a
    /// credential whose claim semantics it has not agreed to.
    #[error("vct is '{found}', expected '{expected}'")]
    UnexpectedVct {
        /// What the caller asked for.
        expected: String,
        /// What the credential declared.
        found: String,
    },
}
