//! Whether a certificate was revoked, from data the caller has.

mod answer;
mod certificate_list;
mod list;
mod reason;
mod responder;
mod standing;
#[cfg(test)]
mod tests;

pub use reason::{Revocation, RevocationReason};
pub use standing::RevocationData;
pub(crate) use standing::{CLOCK_ALLOWANCE, Standing, standing_of, worst_of};
