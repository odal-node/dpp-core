//! Why a signature value could not be put into a JAdES.

/// Why a signature value could not be assembled into a JAdES.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesAssemblyError {
    /// The signature value is empty, so the result would be no signature.
    #[error("the signature value is empty")]
    EmptySignature,
    /// Flattened JWS JSON Serialization could not be encoded.
    #[error("JWS JSON Serialization failed: {0}")]
    Serialization(#[source] serde_json::Error),
}
