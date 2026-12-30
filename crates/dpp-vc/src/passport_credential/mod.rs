//! Passport verifiable-credential construction.
//!
//! `PassportCredential`, `PassportCredentialSubject` and [`passport_iri`], which
//! writes the VC subject id of a passport, are defined in `dpp-domain` and
//! re-exported here. This module builds the credential from them.

mod build;
#[cfg(test)]
mod tests;

pub use build::*;
