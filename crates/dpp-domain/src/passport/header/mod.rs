//! The passport header of EN 18223 clause 4.1.2.1, built from a
//! [`Passport`](super::Passport).

mod carrier_link;
mod error;
mod members;
mod status;
#[cfg(test)]
mod tests;

pub use error::{GranularityConflict, PassportHeaderError};
pub use members::PassportHeader;
pub use status::DppStatus;
