//! W3C Verifiable Credentials for DPP access control.
//!
//! This module implements VC issuance and verification following the
//! W3C Verifiable Credentials Data Model v2.0 specification, adapted
//! to the readers of an EU Digital Product Passport.
//!
//! ## Roles and audiences
//!
//! A credential attests the **role** of its holder ([`CredentialRole`]): a repairer, the
//! purchaser, a market surveillance authority. Two questions follow from it, with an answer
//! each:
//!
//! - **What may they read?** [`ProductGroup::classes_for`](dpp_domain::ProductGroup::classes_for),
//!   asked of the passport's product group. The act of the group decides that, so a repairer
//!   and the purchaser of a battery read different parts of it.
//! - **Who may issue the credential?** The role's [`Audience`], one of the three kinds of
//!   reader in Reg. (EU) 2023/1542 Art. 77(2). A [`TrustedIssuerRegistry`] names the issuers
//!   for each.
//!
//! A third follows for whoever bought a product: **which one?** Their credential names its
//! passports ([`DppCredentialSubject::passports`]). It is good for those and for the passports
//! that replace them, and for no other ([`CredentialRole::is_for_named_passports`]).
//!
//! ## Credential lifecycle
//!
//! 1. An authority issues a `DppAccessCredential` to an operator.
//! 2. The credential is signed into its VC-JWT wire form — see [`jwt`] for the
//!    envelope contract, which binds every issuer that produces one.
//! 3. When requesting data that is not public, the holder presents the VC.
//! 4. The verifier checks the JWS, expiration, revocation status, and scope.

mod builder;
pub mod jwt;
mod revocation;
#[cfg(test)]
mod tests;
mod trust;
mod types;
mod verify;

pub use builder::CredentialBuilder;
pub use jwt::{
    AuthenticationFailure, authenticate_access_credential,
    authenticate_access_credential_with_reason, sign_access_credential,
};
pub use revocation::{REVOCATION_PURPOSE, RevocationOutcome, check_revocation};
pub use trust::{AllowAllIssuers, StaticTrustedIssuers, TrustedIssuerRegistry};
pub use types::{
    Audience, CredentialRole, CredentialStatus, DppAccessCredential, DppCredentialSubject,
};
pub use verify::{
    MalformedCredentialReason, VerificationResult, verify_credential_claims,
    verify_credential_claims_with_trust, verify_credential_with_revocation,
    verify_credential_with_revocation_and_trust,
};
