//! The plausibility checks of a textile's data.

use super::convert::convert;
use crate::plausibility::LintFinding;
use crate::product_group::TextileData;

pub(super) fn lint_textile(t: &TextileData) -> Vec<LintFinding> {
    let fibres: Vec<&str> = t
        .fibre_composition
        .iter()
        .map(|f| f.fibre.as_str())
        .collect();
    let input = dpp_rules::lint::textile::TextileLintInput {
        durability_score: t.durability_score,
        expected_wash_cycles: t.expected_wash_cycles,
        repair_count: t.repair_count,
        repair_history_url: t.repair_history_url.as_deref(),
        prior_use_cycles: t.prior_use_cycles,
        reuse_condition: t.reuse_condition.as_deref(),
        repair_score: t.repair_score,
        disassembly_instructions: t.disassembly_instructions.as_deref(),
        spare_parts_available: t.spare_parts_available,
        microplastic_shedding_mg_per_wash: t.microplastic_shedding_mg_per_wash,
        fibres: &fibres,
    };
    dpp_rules::lint::textile::lint_textile(&input)
        .into_iter()
        .map(convert)
        .collect()
}
