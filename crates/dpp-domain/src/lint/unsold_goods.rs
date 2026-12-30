//! The plausibility checks of the unsold-goods records and of their yearly disclosure.

use chrono::{Datelike, NaiveDate};

use super::convert::convert;
use crate::plausibility::LintFinding;
use crate::unsold_goods::{
    CnCategory, DiscardReason, DiscardRecord, DisclosureScope, UnsoldGoodsReport,
    WasteTreatmentOperation,
};

/// Lints that read one discard record rather than a whole disclosure.
#[must_use]
pub fn lint_discard_record(record: &DiscardRecord) -> Vec<LintFinding> {
    let cn_codes: Vec<&str> = record
        .cn_codes
        .iter()
        .map(crate::identifier::DeclaredCommodityCode::as_str)
        .collect();
    let input = dpp_rules::lint::unsold_goods::DiscardRecordLintInput {
        cn_codes: &cn_codes,
        reason_point: record.reason.map(DiscardReason::article_2_point),
        prepared_for_reuse: record.treatment == WasteTreatmentOperation::PreparingForReuse,
        weight_grams: record.weight.grams,
    };
    dpp_rules::lint::unsold_goods::lint_discard_record(&input)
        .into_iter()
        .map(convert)
        .collect()
}

/// A date as the (year, month, day) the dependency-free rules crate compares.
fn ymd(date: NaiveDate) -> (i32, u32, u32) {
    (date.year(), date.month(), date.day())
}

/// Lints that read a whole unsold-goods disclosure.
///
/// Advisory, like every lint here. A disclosure is not product-group data, so it
/// is linted by itself rather than through [`lint_product_group_data`](super::lint_product_group_data).
#[must_use]
pub fn lint_unsold_goods_report(report: &UnsoldGoodsReport) -> Vec<LintFinding> {
    let lines: Vec<dpp_rules::lint::unsold_goods::DisclosureLineInput<'_>> = report
        .lines
        .iter()
        .map(|l| dpp_rules::lint::unsold_goods::DisclosureLineInput {
            // A line may carry several CN codes (Annex I note (f)); the
            // depth rule is about the first, which is the one the line
            // is filed under.
            cn_category: l.cn_categories.first().map_or("", CnCategory::as_str),
            reason_point: l.reason.map(DiscardReason::article_2_point),
            units: l.units_discarded.value,
            weight_kg: l.weight_kg.value,
            preparing_for_reuse_pct: l.treatment.preparing_for_reuse_pct,
            recycling_pct: l.treatment.recycling_pct,
            other_recovery_pct: l.treatment.other_recovery_pct,
            disposal_pct: l.treatment.disposal_pct,
            unknown_pct: l.treatment.unknown_pct,
        })
        .collect();
    let input = dpp_rules::lint::unsold_goods::UnsoldGoodsLintInput {
        lines: &lines,
        financial_year_start: ymd(report.financial_year.start),
        financial_year_end: ymd(report.financial_year.end),
        consolidated_undertaking_count: match &report.entity.scope {
            DisclosureScope::Consolidated { undertakings } => Some(undertakings.len()),
            DisclosureScope::Standalone => None,
        },
        measures_taken_len: report.measures_taken.trim().chars().count(),
        measures_planned_len: report.measures_planned.trim().chars().count(),
    };
    dpp_rules::lint::unsold_goods::lint_unsold_goods(&input)
        .into_iter()
        .map(convert)
        .collect()
}
