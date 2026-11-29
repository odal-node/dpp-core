//! Errors returned while assembling B-LT validation material.

/// Why B-LT validation evidence could not be added.
#[derive(Debug)]
#[non_exhaustive]
pub enum JadesValidationError {
    /// The signature was not built by the B-T timestamping path.
    RequiresSignatureTimestamp,
    /// No new validation values were supplied.
    EmptyEvidence,
    /// A certificate, CRL, or OCSP response was empty.
    EmptyValue,
    /// Flattened JWS JSON Serialization could not be encoded.
    Serialization(serde_json::Error),
}

impl std::fmt::Display for JadesValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequiresSignatureTimestamp => {
                write!(f, "B-LT validation evidence requires a B-T signature")
            }
            Self::EmptyEvidence => write!(f, "B-LT validation evidence contains no values"),
            Self::EmptyValue => write!(f, "B-LT validation evidence contains an empty DER value"),
            Self::Serialization(error) => write!(f, "JWS JSON Serialization failed: {error}"),
        }
    }
}

impl std::error::Error for JadesValidationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Serialization(error) => Some(error),
            Self::RequiresSignatureTimestamp | Self::EmptyEvidence | Self::EmptyValue => None,
        }
    }
}
