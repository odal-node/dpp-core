//! `dpp-vc` — the trust layer: who may read a passport, and how that is proven.
//!
//! W3C Verifiable Credentials, `did:web` documents, the `did:key` and `did:webvh`
//! DIDs a passport can also be signed under, Bitstring Status List revocation, the
//! IETF Token Status List an SD-JWT VC points at, and the JSON-LD context those are
//! expressed in.
//!
//! Pure (no I/O, no network). Not a `wasm32-unknown-unknown` target: it depends
//! on [`dpp_crypto`], whose RNG requires a platform entropy source.
//!
//! # Trust, not primitives, and not policy
//!
//! Three neighbouring concerns are deliberately **not** here:
//!
//! - **Cryptographic primitives** — JWS, keys, the keystore — are
//!   [`dpp_crypto`], which this crate depends on. Signing bytes is a different
//!   job from deciding whose signature means what.
//! - **The disclosure contract** — `Audience`, `Disclosure`, the per-field
//!   disclosure map and the filter that applies it — describes what a passport
//!   *is*, not who is asking. It lives in `dpp-domain`.
//! - **Projections** — GS1, AAS — render a passport for an ecosystem. They say
//!   nothing about trust.
//!
//! The seam this crate sits on: **a credential establishes which `Audience` a
//! caller holds; the disclosure policy maps that `Audience` to fields.** Those
//! are two questions and they are answered in two places.

mod common;
pub mod credential;
pub mod did_builder;
pub mod did_key;
pub mod did_webvh;
pub mod jose;
pub mod jsonld;
pub mod local_service;
pub mod passport_credential;
pub mod sd_jwt_vc;
pub mod snapshot;
pub mod status_list;
pub mod token_status_list;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use credential::{
    AllowAllIssuers, Audience, CredentialBuilder, CredentialRole, CredentialStatus,
    DppAccessCredential, DppCredentialSubject, MalformedCredentialReason, REVOCATION_PURPOSE,
    RevocationOutcome, StaticTrustedIssuers, TrustedIssuerRegistry, VerificationResult,
    check_revocation, verify_credential_claims, verify_credential_claims_with_trust,
    verify_credential_with_revocation, verify_credential_with_revocation_and_trust,
};
pub use did_builder::{DidWebUrlError, build_did_document, did_for, did_web_document_url};
pub use did_key::{did_key_document, did_key_for};
pub use did_webvh::{
    DidWebvhChangeKeys, DidWebvhError, DidWebvhHistory, DidWebvhLog, DidWebvhVersion,
    DidWebvhWriteError, LogEntryError, did_webvh_log_url, did_webvh_witness_url,
};
pub use jsonld::{REMOTE_CONTEXTS, context_value, frame_passport, passport_context, strip_context};
pub use local_service::LocalIdentityService;
pub use passport_credential::{PassportCredential, PassportCredentialSubject, passport_iri};
pub use sd_jwt_vc::{SdJwtVcError, TYP as SD_JWT_VC_TYP, build_issuer_metadata, vct_for};
pub use snapshot::{CLOCK_SKEW_TOLERANCE, SnapshotBound, verify_snapshot_bound};
pub use status_list::StatusList;

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
