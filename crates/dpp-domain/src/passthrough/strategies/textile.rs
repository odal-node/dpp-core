//! The declared figures of a textile, carried over as they are.

use chrono::NaiveDate;

use super::mismatch::wrong_product_group;
use crate::compliance::{ComplianceError, ComplianceResult};
use crate::ports::compliance::ComplianceStrategy;
use crate::product_group::ProductGroupData;

/// Textile passthrough.
///
/// `co2e_score` is `carbonFootprintKgCo2e`, `recycled_content_pct` is `recycledContentPct`
/// and `repairability_index` is `repairScore`.
///
/// The product group is `provisional` in the catalog — no delegated act is in force —
/// so every field here is a manufacturer declaration against a data model that
/// is not yet ratified. `PassthroughNoValidation` is the only honest status, and
/// `gate_determination` would downgrade a binding one anyway.
#[derive(Debug, Default, Clone, Copy)]
pub struct PassthroughTextileStrategy;

impl ComplianceStrategy for PassthroughTextileStrategy {
    fn product_group_key(&self) -> &str {
        "textile"
    }

    /// Ignores the governing-law date, as every passthrough does: it
    /// selects no rule.
    fn compute(
        &self,
        data: &ProductGroupData,
        _law_in_force_on: Option<NaiveDate>,
    ) -> Result<ComplianceResult, ComplianceError> {
        let ProductGroupData::Textile(textile) = data else {
            return Err(wrong_product_group("textile", data));
        };
        Ok(ComplianceResult {
            co2e_score: textile.carbon_footprint_kg_co2e,
            recycled_content_pct: textile.recycled_content_pct,
            // `repair_score` is the manufacturer's own 0–10 declaration, not the
            // EU 2023/1669 index — which does not apply to textiles at all.
            // Carried verbatim, which is what passthrough means.
            repairability_index: textile.repair_score,
            ..ComplianceResult::passthrough()
        })
    }
}
