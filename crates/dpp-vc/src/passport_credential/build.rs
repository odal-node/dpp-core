//! Building a passport's verifiable credential.

use dpp_domain::PassportId;
pub use dpp_domain::credential::{PassportCredential, PassportCredentialSubject};
pub use dpp_domain::passport_iri;

/// Build the passport verifiable credential signed by `LocalIdentityService::sign_passport`.
pub(crate) fn build_passport_credential(
    issuer_did: String,
    passport_id: PassportId,
    payload_hash: String,
) -> PassportCredential {
    PassportCredential::new(
        issuer_did,
        PassportCredentialSubject {
            id: passport_iri(passport_id),
            payload_hash,
        },
    )
}
