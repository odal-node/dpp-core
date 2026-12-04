//! [`AnnexIRow`] — one line of the report, every cell formatted.

use serde::{Deserialize, Serialize};

use super::AnnexIColumn;
use super::format::{
    format_cn_codes, format_packaging, format_percentage, format_quantity, format_reason,
    format_total_destruction,
};
use crate::unsold_goods::DiscardedProductLine;

/// One row of the Annex I table, in the columns' order.
///
/// Every cell is text, written as the act requires: the host puts each in its
/// column and writes nothing of its own. [`Self::cells`] gives them in the order of
/// the table's [`columns`](super::AnnexITable::columns).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnexIRow {
    /// "Product category (CN code)": the line's CN codes.
    pub product_category: String,
    /// "Description".
    pub description: String,
    /// "Number of units discarded", with `±` where estimated.
    pub units_discarded: String,
    /// "Total weight of units discarded (kg)", with `±` where estimated.
    pub weight_kg: String,
    /// "Packaging included in the weight of units discarded?": `Yes` or `No`.
    pub packaging_included: String,
    /// "Reason for discarding": the cited point of Del. Reg. (EU) 2026/296 Art. 2
    /// and the line's detail.
    pub reason: String,
    /// "Preparing for reuse (in %)".
    pub preparing_for_reuse: String,
    /// "Recycling (in %)".
    pub recycling: String,
    /// "Other recovery, e.g. energy recovery (in %)".
    pub other_recovery: String,
    /// "Disposal (in %)".
    pub disposal: String,
    /// "Total destruction (in %)", derived from recycling, other recovery and
    /// disposal.
    pub total_destruction: String,
    /// "Unknown (in %)".
    pub unknown: String,
}

impl AnnexIRow {
    /// The cells in the order of the table's columns.
    #[must_use]
    pub fn cells(&self) -> [&str; AnnexIColumn::COUNT] {
        [
            &self.product_category,
            &self.description,
            &self.units_discarded,
            &self.weight_kg,
            &self.packaging_included,
            &self.reason,
            &self.preparing_for_reuse,
            &self.recycling,
            &self.other_recovery,
            &self.disposal,
            &self.total_destruction,
            &self.unknown,
        ]
    }

    pub(super) fn from_line(line: &DiscardedProductLine) -> Self {
        let treatment = &line.treatment;
        Self {
            product_category: format_cn_codes(&line.cn_categories),
            description: line.description.clone(),
            units_discarded: format_quantity(line.units_discarded),
            weight_kg: format_quantity(line.weight_kg),
            packaging_included: format_packaging(line.packaging_included).to_owned(),
            reason: format_reason(line.reason, line.reason_detail.as_deref()),
            preparing_for_reuse: format_percentage(treatment.preparing_for_reuse_pct.into()),
            recycling: format_percentage(treatment.recycling_pct.into()),
            other_recovery: format_percentage(treatment.other_recovery_pct.into()),
            disposal: format_percentage(treatment.disposal_pct.into()),
            total_destruction: format_total_destruction(treatment),
            unknown: format_percentage(treatment.unknown_pct.into()),
        }
    }
}
