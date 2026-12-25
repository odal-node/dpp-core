//! What a time-stamp token states.

use chrono::{DateTime, Utc};

use super::token::TIME_STAMPING;
use crate::x509::path::{CertificatePath, CertificatePathError, Given, find_path};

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

    /// Follow the certificate of the service to one of `anchors` (RFC 5280 §6.1).
    ///
    /// `anchors` are the certificates, in DER, that the caller trusts for time-stamping: those of
    /// issuers, or of the service itself, as a trusted list names it. `more` are certificates
    /// that may lie between, next to the ones in the token. Neither those nor `more` are trusted.
    ///
    /// Every certificate of the path, with the anchor, is valid at `at`, which is now for a token
    /// that is judged now. A certificate that has ended since is refused, although the token may
    /// have been good. Names are compared as they are written.
    ///
    /// An anchor that issued a certificate has to state in its own that it may, like any other
    /// issuer. That is stricter than RFC 5280, and a certificate of version 1 cannot state it. One
    /// that is the certificate of the service itself does not have to.
    ///
    /// **Revocation is not looked at.** A path says that the service had its certificate from
    /// somebody the caller trusts, and not that it still has it. [`judge`](Self::judge) looks at
    /// both.
    ///
    /// # Errors
    ///
    /// [`CertificatePathError`], if no path was found. That does not say that the token is false.
    pub fn find_path(
        &self,
        more: &[Vec<u8>],
        anchors: &[Vec<u8>],
        at: DateTime<Utc>,
    ) -> Result<CertificatePath, CertificatePathError> {
        find_path(&self.given(more, anchors, at))
    }

    pub(super) fn given<'a>(
        &'a self,
        more: &'a [Vec<u8>],
        anchors: &'a [Vec<u8>],
        at: DateTime<Utc>,
    ) -> Given<'a> {
        Given {
            certificate: &self.certificate,
            more,
            in_token: &self.other_certificates,
            anchors,
            usage: TIME_STAMPING,
            at,
        }
    }
}
