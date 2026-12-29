//! `IdentityPort` — async trait for passport signing and JWS verification.

use async_trait::async_trait;

use crate::error::DppError;
use crate::{credential::SignedCredential, passport::PassportId};

/// Port trait for identity operations — signing and DID management.
#[async_trait]
pub trait IdentityPort: Send + Sync {
    /// Sign the canonical JSON payload for a passport, returning a compact JWS and a credential.
    ///
    /// Both are for readers who may see all of `payload`, the credential too, because it contains a
    /// hash over it ([`SignedCredential`]).
    async fn sign_passport(
        &self,
        passport_id: PassportId,
        payload: &serde_json::Value,
    ) -> Result<SignedCredential, DppError>;

    /// Verify a JWS signature against the issuer's published DID document.
    async fn verify_signature(
        &self,
        jws: &str,
        payload: &serde_json::Value,
    ) -> Result<bool, DppError>;

    /// Fetch this node's own current `did:web` document — the same document
    /// external verifiers resolve, snapshotted for embedding in an evidence
    /// dossier so a verifier checks signatures against the exact document
    /// current at generation time.
    async fn own_did_document(&self) -> Result<serde_json::Value, DppError>;
}
