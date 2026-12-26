//! What a time-stamp token states.

use chrono::{DateTime, Utc};

/// What a time-stamping service signed: these bytes existed at [`time`](Self::time).
///
/// **It is a claim of whoever holds the key of [`certificate`](Self::certificate).** Compare the
/// certificate with the one of a service you trust before you rely on the time.
///
/// [`read_time_stamp_token`](super::read_time_stamp_token) alone makes one, so having it means that
/// the token was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeStampStatement {
    pub(super) time: DateTime<Utc>,
    pub(super) policy: String,
    pub(super) certificate: Vec<u8>,
    pub(super) other_certificates: Vec<Vec<u8>>,
}

impl TimeStampStatement {
    /// When the service saw the hash of the bytes. The bytes can be older.
    #[must_use]
    pub const fn time(&self) -> DateTime<Utc> {
        self.time
    }

    /// The object identifier of the policy the service states, in dotted form.
    #[must_use]
    pub fn policy(&self) -> &str {
        &self.policy
    }

    /// The certificate of the service, in DER, as it is in the token.
    #[must_use]
    pub fn certificate(&self) -> &[u8] {
        &self.certificate
    }

    /// Every other certificate in the token, in DER. Nobody signed this list: a service puts
    /// its issuers here to help, and anybody can add one.
    #[must_use]
    pub fn other_certificates(&self) -> &[Vec<u8>] {
        &self.other_certificates
    }
}
