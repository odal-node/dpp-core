//! What can go wrong with DER and a signature, wherever they stand.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum X509Error {
    #[error("it cannot be read: {0}")]
    Malformed(String),
    #[error("it uses {0}, which is not supported")]
    Unsupported(String),
    #[error("the signature does not verify")]
    BrokenSignature,
    #[error("the key is too short")]
    WeakKey,
}

impl From<der::Error> for X509Error {
    fn from(error: der::Error) -> Self {
        Self::Malformed(error.to_string())
    }
}
