//! What a plausibility lint reports: value objects, and nothing that decides.
//!
//! These are **persisted domain values**: they are serialised onto
//! `Passport::lint_result` and travel on the wire. The checks that produce them are in
//! [`crate::lint`], which reads the passport's data and so sits above it. Holding the
//! values there as well made the passport import the module that judges it.

mod finding;
mod result;

pub use finding::{LintFinding, LintSeverity};
pub use result::LintResult;
