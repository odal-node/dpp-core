//! [`DisclosedTotals`] — the figures a disclosure states for the year.

use serde::{Deserialize, Serialize};

use crate::unsold_goods::DiscardedProductLine;

/// The number of units and the weight a disclosure states for a financial year, as
/// the sum of its lines.
///
/// Annex III compares "the disclosed number or weight" with the documentation, so
/// these are the figures the table carries: the weight is the sum of the lines'
/// whole kilogrammes (Annex I Section 2), not the sum of the discards' grams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisclosedTotals {
    /// The units, summed over the lines (Annex I note (f)).
    pub units: u64,
    /// The weight in kilogrammes, summed over the lines (Annex I note (g)).
    pub weight_kg: u64,
}

impl DisclosedTotals {
    /// The totals of a disclosure's lines, such as `UnsoldGoodsReport::lines` or
    /// `Aggregation::lines`. A sum that would overflow stops at `u64::MAX`.
    #[must_use]
    pub fn from_lines(lines: &[DiscardedProductLine]) -> Self {
        lines.iter().fold(
            Self {
                units: 0,
                weight_kg: 0,
            },
            |totals, line| Self {
                units: totals.units.saturating_add(line.units_discarded.value),
                weight_kg: totals.weight_kg.saturating_add(line.weight_kg.value),
            },
        )
    }
}
