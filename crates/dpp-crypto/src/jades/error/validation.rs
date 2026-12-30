//! Why validation evidence could not be added.

/// Why B-LT validation evidence could not be added.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesValidationError {
    /// The signature was not built by the B-T timestamping path.
    #[error("B-LT validation evidence requires a B-T signature")]
    RequiresSignatureTimestamp,
    /// The signature carries more than one `sigTst`, and the evidence type holds the
    /// validation values of one.
    #[error("B-LT validation evidence supports exactly one signature time-stamp")]
    MultipleSignatureTimestamps,
    /// No new validation values were supplied.
    #[error("B-LT validation evidence contains no values")]
    EmptyEvidence,
    /// A certificate, CRL, or OCSP response was empty.
    #[error("B-LT validation evidence contains an empty DER value")]
    EmptyValue,
    /// Flattened JWS JSON Serialization could not be encoded.
    #[error("JWS JSON Serialization failed: {0}")]
    Serialization(#[source] serde_json::Error),
}
