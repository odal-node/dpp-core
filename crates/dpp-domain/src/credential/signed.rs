//! [`SignedCredential`] — a passport credential with its JWS proof.

use serde::{Deserialize, Serialize};

use super::passport::PassportCredential;

/// A DPP Verifiable Credential with its JWS proof signature.
///
/// **Both give the signed payload away.** The JWS contains it. The credential contains a hash over
/// all of it, and whoever knows the rest can try values for a field they may not see until the hash
/// fits. So show either only to a reader who may see the whole payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedCredential {
    /// Structured W3C VC 2.0 passport credential.
    pub credential: PassportCredential,
    /// Compact JWS signature string (header.payload.signature).
    pub jws: String,
    /// The DID of the issuer (manufacturer or Odal on their behalf).
    pub issuer_did: String,
}
