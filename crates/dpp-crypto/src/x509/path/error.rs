//! Why there is no path to a trust anchor.

use super::search::LONGEST_PATH;
use crate::x509::X509Error;

/// Why no path from a certificate to one of the given trust anchors was found.
///
/// **None of these says that the certificate is false.** Another anchor, or a certificate that
/// was not given, may complete the path. Where several paths were tried, the reason is the one
/// that ended the longest.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum CertificatePathError {
    /// The certificate itself or an anchor is not a certificate in DER, or an extension that has
    /// to be processed cannot be read.
    #[error("a certificate cannot be read: {0}")]
    Malformed(String),
    /// A certificate uses an algorithm or an extension that this crate does not process.
    #[error("a certificate uses {0}, which is not supported")]
    Unsupported(String),
    /// Nothing that was given issued the last certificate of the path.
    #[error("the issuer of a certificate was not given")]
    NoIssuer,
    /// A certificate had not begun or had ended.
    #[error("a certificate was not valid at the time to judge by")]
    OutsideValidity,
    /// A certificate signed another, and may not.
    #[error("a certificate may not issue the one below it: {0}")]
    MayNotIssue(&'static str),
    /// A signature does not verify with the key of the certificate above.
    #[error("the signature on a certificate does not verify")]
    BrokenSignature,
    /// An RSA key of less than 2048 bits.
    #[error("a key is too short")]
    WeakKey,
    /// The path goes on for longer than it is followed.
    #[error("the path is longer than {LONGEST_PATH} certificates")]
    TooLong,
    /// The search was given up, because there are too many ways to go.
    #[error("there are too many certificates to search")]
    TooMany,
}

impl From<X509Error> for CertificatePathError {
    fn from(error: X509Error) -> Self {
        match error {
            X509Error::Malformed(what) => Self::Malformed(what),
            X509Error::Unsupported(what) => Self::Unsupported(what),
            X509Error::BrokenSignature => Self::BrokenSignature,
            X509Error::WeakKey => Self::WeakKey,
        }
    }
}
