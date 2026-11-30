//! Errors returned while assembling signature and archive time-stamps.

use super::super::validation::JadesValidationError;

/// Why a JAdES-B-T signature could not be assembled.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesTimestampError<E> {
    /// The signature value is empty, so there is nothing to time-stamp.
    #[error("the signature value is empty, so there is nothing to time-stamp")]
    EmptySignature,
    /// The protected header names the signing certificate only through `x5c`.
    ///
    /// Table 1 asks of every baseline level the service "signing a reference of the signing
    /// certificate", which `x5t#S256`, `x5t#o` and `sigX5ts` provide and `x5c` does not. A
    /// B-T signature built on this header would fail as baseline, and could not be repaired
    /// without signing again, so it is refused before the port is asked for a token. Use
    /// `CertificateRef::ChainWithThumbprint`, which carries both.
    #[error(
        "the protected header has no signing-certificate digest, which a baseline signature needs"
    )]
    NoCertificateDigest,
    /// The time-stamping port failed.
    #[error("time-stamping authority failed: {0}")]
    Authority(#[source] E),
    /// The port returned no DER-encoded token.
    #[error("time-stamping authority returned an empty token")]
    EmptyToken,
    /// The port returned bytes that are not an RFC 3161 `TimeStampToken`.
    ///
    /// The usual cause is returning the whole `TimeStampResp`, or base64 or PEM text,
    /// where the DER `TimeStampToken` inside the response was meant.
    #[error("time-stamping authority returned bytes that are not a DER RFC 3161 TimeStampToken")]
    NotATimeStampToken,
    /// The flattened JWS JSON Serialization could not be encoded.
    #[error("JWS JSON Serialization failed: {0}")]
    Serialization(#[source] serde_json::Error),
}

/// Why a JAdES archive time-stamp could not be assembled.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum JadesArchiveTimestampError<E> {
    /// Archive time-stamping requires validation evidence added through B-LT.
    #[error("archive time-stamping requires B-LT validation evidence")]
    RequiresLongTermEvidence,
    /// Initial archive time-stamping is unavailable after the first `arcTst`.
    #[error("an archive time-stamp is already present; use the renewal operation")]
    ArchiveAlreadyPresent,
    /// Renewal requires a signature that already carries an `arcTst`.
    #[error("archive renewal requires an existing arcTst")]
    RequiresArchiveTimestamp,
    /// The archive time-stamping port failed.
    #[error("archive time-stamping authority failed: {0}")]
    Authority(#[source] E),
    /// The port returned no DER-encoded token.
    #[error("archive time-stamping authority returned an empty token")]
    EmptyToken,
    /// The port returned bytes that are not an RFC 3161 `TimeStampToken`.
    ///
    /// The usual cause is returning the whole `TimeStampResp`, or base64 or PEM text,
    /// where the DER `TimeStampToken` inside the response was meant.
    #[error(
        "archive time-stamping authority returned bytes that are not a DER RFC 3161 TimeStampToken"
    )]
    NotATimeStampToken,
    /// ETSI archive message-imprint canonicalization failed.
    #[error("archive message-imprint canonicalization failed: {0}")]
    Canonicalization(#[source] anyhow::Error),
    /// Validation values could not be represented.
    #[error("invalid archive validation values: {0}")]
    Validation(#[source] JadesValidationError),
    /// Flattened JWS JSON Serialization could not be encoded.
    #[error("JWS JSON Serialization failed: {0}")]
    Serialization(#[source] serde_json::Error),
}
