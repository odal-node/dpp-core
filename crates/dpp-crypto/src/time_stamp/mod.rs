//! What an RFC 3161 time-stamp token proves.
//!
//! A time-stamping service signs the hash of some bytes together with the time. Whoever holds
//! the bytes and the token can see later that the bytes existed by then.
//!
//! 1. [`read_time_stamp_token`] checks everything about a token that needs nothing from
//!    outside, and returns what it states.
//! 2. [`TimeStampStatement::judge`] says whether that holds, with the trust anchors and the
//!    revocation data the caller gives. [`TimeStampStatement::find_path`] is the part of it
//!    without revocation.
//!
//! **A statement alone is not a trusted time.** Anybody can run a service, give it any name and
//! set its clock to any day.
//!
//! # What is not done
//!
//! - Nothing is fetched, and no trusted list is read. Which services count is the caller's to
//!   decide, by the anchors.
//! - A token is judged at one time, and every certificate has to be valid then. A token whose
//!   service has ended since needs a proof that it existed before, which a later time-stamp
//!   over it can give (ETSI EN 319 102-1 §5.6).
//! - An anchor counts for as long as its own certificate does. A trusted list can end one earlier,
//!   and the caller leaves that one out (the sunset date of ETSI EN 319 102-1 §5.2.6.4).
//! - The accuracy a service states is not taken into account.
//!
//! # What was stamped
//!
//! The caller says which bytes. For a signature time-stamp of a JWS or a JAdES signature they are
//! the ASCII bytes of the base64url signature value, as
//! [`TimestampAuthority`](crate::jades::TimestampAuthority) receives them.

mod error;
mod signed_data;
mod statement;
#[cfg(test)]
mod tests;
mod token;
mod verdict;

pub use crate::x509::path::{CertificatePath, CertificatePathError};
pub use crate::x509::revocation::{Revocation, RevocationData, RevocationReason};
pub use error::TimeStampTokenError;
pub use statement::TimeStampStatement;
pub use token::read_time_stamp_token;
pub use verdict::{TimeStampVerdict, Undetermined};
