//! Errors returned while constructing and restoring JAdES signatures.

/// Why B-LT validation evidence could not be added.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesValidationError {
    /// The signature was not built by the B-T timestamping path.
    #[error("B-LT validation evidence requires a B-T signature")]
    RequiresSignatureTimestamp,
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

/// Why an archived JAdES signature could not be restored for renewal.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesRestoreError {
    /// The input is not flattened JWS JSON Serialization or is not well formed.
    #[error("flattened JWS JSON Serialization is malformed or unsupported")]
    InvalidSerialization,
    /// The payload or signature segment is not canonical Base64url.
    #[error("the JWS payload or signature segment is not canonical Base64url")]
    InvalidSegmentEncoding,
    /// The unprotected JWS header has no `etsiU` component array.
    #[error("the flattened JWS has no etsiU component array")]
    MissingEtsiU,
    /// The unprotected JWS header contains parameters this type cannot preserve.
    #[error("the unprotected JWS header contains unsupported parameters")]
    UnsupportedUnprotectedParameter,
    /// The `etsiU` array is empty or is not an array.
    #[error("the etsiU value must be a non-empty array")]
    InvalidEtsiU,
    /// The `etsiU` array mixes clear JSON and Base64url components.
    #[error("etsiU components mix clear JSON and Base64url encodings")]
    MixedEtsiUEncoding,
    /// A Base64url component cannot be decoded as JSON.
    #[error("invalid Base64url-encoded etsiU component at index {index}")]
    InvalidEtsiUEncoding {
        /// Zero-based index of the invalid component.
        index: usize,
    },
    /// An `etsiU` component is not a one-property JSON object.
    #[error("etsiU component at index {index} is not a one-property object")]
    InvalidEtsiUComponent {
        /// Zero-based index of the invalid component.
        index: usize,
    },
    /// The components do not carry the required B-T, B-LT and B-LTA stages.
    #[error("the signature does not contain a restorable B-LTA archive")]
    NotArchived,
}
