//! One run of the whole lint pack, as a passport stores it.

use chrono::Utc;

use super::dispatch::lint_product_group_data;
use crate::plausibility::LintResult;
use crate::product_group::ProductGroupData;

/// Run the plausibility lint pack against `data`, stamping `assessed_at` as
/// `Utc::now()`.
#[must_use]
pub fn run_lint_pack(data: &ProductGroupData) -> LintResult {
    let now = Utc::now();
    LintResult {
        pack_version: dpp_rules::lint::LINT_PACK_VERSION.to_owned(),
        findings: lint_product_group_data(data, now),
        assessed_at: now,
    }
}
