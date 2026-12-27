//! `did:webvh`: a web address with a signed history of its keys.
//!
//! The DID is `did:webvh:<code>:<address>`. Like a `did:web`, the address says where the
//! file is. The file is not one document but a log with an entry for every change, and
//! the code is a hash of the first entry. Each entry is signed by a key an earlier one
//! named, and holds the hash of the entry before it. So the log can be checked wherever it
//! came from: from the website, from a copy, or from a file that travels with a passport.
//!
//! [`did_webvh_log_url`] gives the URL of the log, and [`DidWebvhHistory::read`] checks the
//! log itself. [`DidWebvhLog`] writes one. Where witnesses approve the changes, their proofs
//! are in a second file, at [`did_webvh_witness_url`], and
//! [`DidWebvhHistory::read_witnessed`] checks both. None of them does any I/O. The fetch is
//! the caller's, under the contract in `IDENTITY.md`, and so is storing and publishing.
//!
//! # What a checked history says, and what it does not
//!
//! - **It is complete up to its last entry, and says nothing about later ones.** A log with
//!   its newest entries cut off is a valid log. Whoever supplies a copy can supply an old
//!   one, from before a key was withdrawn. Only the website, or somebody else who watches
//!   the log, can say that nothing came after. A verdict from a copy is a verdict as of the
//!   [`version_time`](DidWebvhVersion::version_time) of its last entry.
//!   The exception is a log its maker [finished](DidWebvhHistory::is_finished): nothing can
//!   follow it.
//! - **It does not say who the maker is.** Anybody can start a log and name any address in
//!   its first entry, and then "move" to their own. The method says so itself: earlier
//!   addresses are to be ignored. That the log is served at an address today is what ties
//!   it to that address.
//! - **The times in it are the maker's own statement.** They only grow from entry to entry.
//! - **The witnesses are the maker's choice.** The log names them by their keys, and the maker
//!   can hold those keys too. Whether anybody independent approved a change is for a reader to
//!   know who trusts one of them.
//!
//! # What is supported
//!
//! *The did:webvh DID Method v1.0* of the Decentralized Identity Foundation
//! (<https://identity.foundation/didwebvh/v1.0/>, read on 2026-12-27). A
//! host with an escape or with characters outside ASCII is refused: a name in another script
//! is read in its `xn--` form. A log with witnesses is read and not written.
//!
//! What is written always announces the keys for the next change, which the method leaves
//! open. Without it, whoever steals the key that made the last change has the DID. Only the
//! end of a log is not announced.

mod change_keys;
mod entry;
mod error;
mod history;
mod identifier;
mod log;
mod parameters;
mod passport_keys;
mod proof;
mod version;
mod witness;

pub use change_keys::DidWebvhChangeKeys;
pub use error::{DidWebvhError, DidWebvhWriteError, LogEntryError};
pub use history::DidWebvhHistory;
pub use identifier::{did_webvh_log_url, did_webvh_witness_url};
pub use log::DidWebvhLog;
pub use version::DidWebvhVersion;

#[cfg(test)]
mod tests;
