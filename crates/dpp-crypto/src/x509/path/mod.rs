//! A path from a certificate to a trust anchor (RFC 5280 §6.1).

mod error;
mod issuer;
mod search;
#[cfg(test)]
mod tests;

pub use error::CertificatePathError;
pub use search::CertificatePath;
pub(crate) use search::{Given, find_path, find_path_that};
