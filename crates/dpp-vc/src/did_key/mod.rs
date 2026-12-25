//! `did:key`: a DID that is nothing but a public key.
//!
//! There is no document to fetch, because the DID holds everything the document would
//! say. So it needs no website and no connection, and it has no way to change: a new
//! key is a new DID, and a key that was stolen cannot be taken back.
//!
//! **A signature by a `did:key` says that the holder of that key signed. It says nothing
//! about who that is.** Anybody makes such a DID in a moment, so a reader has to know
//! from somewhere else, such as a marking on the product, which one is the maker's.
//!
//! The DID is what follows `did:key:` in the *did:key Method* of the W3C Credentials
//! Community Group (<https://w3c-ccg.github.io/did-key-spec/>, the draft v0.9, read on
//! 2026-12-24): a [Multikey](dpp_crypto::jws::PublicKey::multikey).

mod document;

pub use document::{did_key_document, did_key_for};

#[cfg(test)]
mod tests;
