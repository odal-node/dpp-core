//! [`LintResult`]: what running the lint pack over a passport found.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::finding::LintFinding;

/// The result of running the plausibility lint pack against a passport's
/// product group data. Never gates publish — see
/// [`crate::passport::Passport::lint_result`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintResult {
    /// The `dpp_rules::lint::LINT_PACK_VERSION` that produced `findings`.
    pub pack_version: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<LintFinding>,
    pub assessed_at: DateTime<Utc>,
}
