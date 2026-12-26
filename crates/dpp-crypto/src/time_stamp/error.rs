//! Why a time-stamp token was refused.

use crate::x509::X509Error;

/// Why [`read_time_stamp_token`](super::read_time_stamp_token) refused a token.
///
/// [`Malformed`](Self::Malformed) and [`Unsupported`](Self::Unsupported) say that this crate
/// cannot judge the token, which may be good. Every other variant says that it does not prove
/// what it is shown for.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum TimeStampTokenError {
    /// The bytes are not a token in DER.
    #[error("the time-stamp token cannot be read: {0}")]
    Malformed(String),
    /// The token uses an algorithm or an extension that this crate does not know.
    #[error("the time-stamp token uses {0}, which is not supported")]
    Unsupported(String),
    /// The token is for other bytes than the ones given.
    #[error("the time-stamp token was made for other bytes")]
    OtherBytes,
    /// What the token states is not what its service signed.
    #[error("the time-stamp token was changed after it was signed")]
    Changed,
    /// The signature does not verify with the certificate in the token.
    #[error("the signature of the time-stamp token does not verify")]
    BrokenSignature,
    /// The signed part does not name the certificate that is in the token, or names another one
    /// (RFC 3161 §2.4.2, RFC 5816 §2.2.1).
    /// Another certificate for the same key could stand in its place.
    #[error("the time-stamp token does not name the certificate that signed it")]
    CertificateNotNamed,
    /// RFC 3161 §2.3: the certificate has one extended key usage, time-stamping, and the
    /// extension is critical. If it states a key usage as well, that is for signing (RFC 5280
    /// §4.2.1.12).
    #[error("the certificate in the time-stamp token is not one for time-stamping alone")]
    NotForTimeStamping,
    /// The stated time is before the certificate began or after it ended, or it is outside the
    /// period in which the key may sign, if the certificate states one.
    #[error("the certificate in the time-stamp token was not valid at the stated time")]
    OutsideValidity,
    /// An RSA key of less than 2048 bits.
    #[error("the key in the time-stamp token is too short")]
    WeakKey,
}

impl From<der::Error> for TimeStampTokenError {
    fn from(error: der::Error) -> Self {
        Self::Malformed(error.to_string())
    }
}

impl From<X509Error> for TimeStampTokenError {
    fn from(error: X509Error) -> Self {
        match error {
            X509Error::Malformed(what) => Self::Malformed(what),
            X509Error::Unsupported(what) => Self::Unsupported(what),
            X509Error::BrokenSignature => Self::BrokenSignature,
            X509Error::WeakKey => Self::WeakKey,
        }
    }
}

pub(super) fn malformed(what: &str) -> TimeStampTokenError {
    TimeStampTokenError::Malformed(what.to_owned())
}
