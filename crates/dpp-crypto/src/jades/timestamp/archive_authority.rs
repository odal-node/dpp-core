//! The RFC 3161 port for JAdES archive time-stamps.

/// A port that obtains RFC 3161 tokens for JAdES archive time-stamps.
///
/// Implementations live with the application and may perform I/O. They receive
/// the exact archive message-imprint input assembled by this crate, and return
/// the DER-encoded token after validating the RFC 3161 response and imprint.
pub trait ArchiveTimestampAuthority {
    /// The error returned when the time-stamping service cannot issue a token.
    type Error: std::error::Error + Send + Sync + 'static;

    /// Obtain a token for the exact archive message-imprint input.
    fn timestamp_archive(&self, archive_imprint_input: &[u8]) -> Result<Vec<u8>, Self::Error>;
}
