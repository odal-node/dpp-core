//! A reference to a document a passport points to: where it is, and what it is.
//!
//! Shared by every product group, so a typed pointer to a declaration, a manual
//! or a test report has one shape wherever it appears.

mod error;
mod reference;
#[cfg(test)]
mod tests;

pub use error::DocumentReferenceError;
pub use reference::DocumentReference;
