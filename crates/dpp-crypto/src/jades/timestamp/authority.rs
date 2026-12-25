//! The RFC 3161 port for JAdES signature time-stamps.

/// A port that obtains RFC 3161 time-stamp tokens for JWS signature values.
///
/// Implementations live with the application and may perform I/O. They receive
/// the ASCII bytes of the base64url-encoded JWS Signature Value, and return the
/// DER-encoded `TimeStampToken` after validating the RFC 3161 response and its
/// message imprint. `time_stamp::read_time_stamp_token`, behind the feature `time-stamp`,
/// checks the token and its imprint, and returns the certificate to judge.
pub trait TimestampAuthority {
    /// The error returned when the time-stamping service cannot issue a token.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Obtain a token for the exact encoded signature value.
    fn timestamp(&self, signature_value_base64url: &[u8]) -> Result<Vec<u8>, Self::Error>;
}
