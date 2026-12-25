//! What an RFC 3161 time-stamp token proves.
//!
//! A time-stamping service signs the hash of some bytes together with the time. Whoever holds
//! the bytes and the token can see later that the bytes existed by then.
//! [`read_time_stamp_token`] checks everything about a token that needs no trust anchor, and
//! returns what it states.
//!
//! # What it does not say
//!
//! **It does not say that the service can be trusted.** Anybody can run one, give it any name
//! and set its clock to any day. A [`TimeStampStatement`] carries the certificate of the service,
//! and it is worth what the caller knows about that certificate: that it is the one of a service
//! the caller chose, or that a trusted list names it. The certificate is not followed to its
//! issuer and is not looked up for revocation. That is ETSI EN 319 102-1, and it needs data from
//! outside.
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

pub use error::TimeStampTokenError;
pub use statement::TimeStampStatement;
pub use token::read_time_stamp_token;
