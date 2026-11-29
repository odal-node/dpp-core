//! Errors returned while assembling signature and archive time-stamps.

use super::super::validation::JadesValidationError;

/// Why a JAdES-B-T signature could not be assembled.
#[derive(Debug)]
#[non_exhaustive]
pub enum JadesTimestampError<E> {
    /// The time-stamping port failed.
    Authority(E),
    /// The port returned no DER-encoded token.
    EmptyToken,
    /// The flattened JWS JSON Serialization could not be encoded.
    Serialization(serde_json::Error),
}

impl<E: std::fmt::Display> std::fmt::Display for JadesTimestampError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Authority(error) => write!(f, "time-stamping authority failed: {error}"),
            Self::EmptyToken => write!(f, "time-stamping authority returned an empty token"),
            Self::Serialization(error) => write!(f, "JWS JSON Serialization failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for JadesTimestampError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Authority(error) => Some(error),
            Self::EmptyToken => None,
            Self::Serialization(error) => Some(error),
        }
    }
}

/// Why a JAdES archive time-stamp could not be assembled.
#[derive(Debug)]
#[non_exhaustive]
pub enum JadesArchiveTimestampError<E> {
    /// Archive time-stamping requires validation evidence added through B-LT.
    RequiresLongTermEvidence,
    /// Initial archive time-stamping is unavailable after the first `arcTst`.
    ArchiveAlreadyPresent,
    /// Renewal requires a signature that already carries an `arcTst`.
    RequiresArchiveTimestamp,
    /// The archive time-stamping port failed.
    Authority(E),
    /// The port returned no DER-encoded token.
    EmptyToken,
    /// ETSI archive message-imprint canonicalization failed.
    Canonicalization(anyhow::Error),
    /// Validation values could not be represented.
    Validation(JadesValidationError),
    /// Flattened JWS JSON Serialization could not be encoded.
    Serialization(serde_json::Error),
}

impl<E: std::fmt::Display> std::fmt::Display for JadesArchiveTimestampError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::RequiresLongTermEvidence => {
                write!(f, "archive time-stamping requires B-LT validation evidence")
            }
            Self::ArchiveAlreadyPresent => write!(
                f,
                "an archive time-stamp is already present; use the renewal operation"
            ),
            Self::RequiresArchiveTimestamp => {
                write!(f, "archive renewal requires an existing arcTst")
            }
            Self::Authority(error) => write!(f, "archive time-stamping authority failed: {error}"),
            Self::EmptyToken => {
                write!(f, "archive time-stamping authority returned an empty token")
            }
            Self::Canonicalization(error) => {
                write!(
                    f,
                    "archive message-imprint canonicalization failed: {error}"
                )
            }
            Self::Validation(error) => write!(f, "invalid archive validation values: {error}"),
            Self::Serialization(error) => write!(f, "JWS JSON Serialization failed: {error}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for JadesArchiveTimestampError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Authority(error) => Some(error),
            Self::Canonicalization(error) => Some(error.as_ref()),
            Self::Validation(error) => Some(error),
            Self::Serialization(error) => Some(error),
            Self::RequiresLongTermEvidence
            | Self::ArchiveAlreadyPresent
            | Self::RequiresArchiveTimestamp
            | Self::EmptyToken => None,
        }
    }
}
