//! The rules between a battery's fields that its JSON schema cannot state.

use super::super::common::cross_field::{link_error, link_or_text_error};
use super::BatteryData;
use crate::field_error::FieldError;

/// Validate a battery's operating temperature range (`min < max` when both are
/// declared). Delegates to [`dpp_rules`].
pub fn validate_battery_operating_temp(
    min_c: Option<f64>,
    max_c: Option<f64>,
) -> Result<(), String> {
    dpp_rules::batteries::chemistry::validate_operating_temp_range(min_c, max_c)
}

/// Metals declared with recycled content `> 0` that the battery chemistry does
/// not contain (a data-integrity contradiction, e.g. cobalt on LFP). Delegates
/// to [`dpp_rules`]. `chemistry` is the serde code (`"LFP"`, `"NMC"`, …).
pub fn battery_recycled_chemistry_conflicts(
    chemistry: &str,
    cobalt_pct: Option<f64>,
    lithium_pct: Option<f64>,
    nickel_pct: Option<f64>,
    lead_pct: Option<f64>,
) -> Vec<&'static str> {
    dpp_rules::batteries::recycled_content::recycled_content_chemistry_conflicts(
        chemistry,
        cobalt_pct,
        lithium_pct,
        nickel_pct,
        lead_pct,
    )
}

pub(super) fn cross_field_errors(battery: &BatteryData) -> Vec<FieldError> {
    let mut errors = Vec::new();
    // The schema asks for one character, and a space is one.
    if battery.battery_chemistry.wire_str().trim().is_empty() {
        errors.push(FieldError {
            field: "/batteryChemistry".to_owned(),
            message: "the chemistry must be named".to_owned(),
        });
    }
    // Operating temperature range must be physically coherent (min < max).
    if let Err(message) =
        validate_battery_operating_temp(battery.operating_temp_min_c, battery.operating_temp_max_c)
    {
        errors.push(FieldError {
            field: "/operatingTempMinC".to_owned(),
            message,
        });
    }
    // Recycled content declared for a metal the chemistry does not contain
    // is a data-integrity contradiction (e.g. cobalt on LFP).
    let chemistry = battery.battery_chemistry.wire_str();
    for metal in battery_recycled_chemistry_conflicts(
        chemistry,
        battery.recycled_content_cobalt_pct,
        battery.recycled_content_lithium_pct,
        battery.recycled_content_nickel_pct,
        battery.recycled_content_lead_pct,
    ) {
        let field = match metal {
            "cobalt" => "/recycledContentCobaltPct",
            "lithium" => "/recycledContentLithiumPct",
            "nickel" => "/recycledContentNickelPct",
            "lead" => "/recycledContentLeadPct",
            _ => "/recycledContent",
        };
        errors.push(FieldError {
            field: field.to_owned(),
            message: format!(
                "{metal} recycled content declared for a {chemistry} battery, \
                 which contains no {metal}"
            ),
        });
    }
    errors.extend(link_error(
        "dueDiligenceUrl",
        battery.due_diligence_url.as_deref(),
    ));
    errors.extend(link_or_text_error(
        "disassemblyInstructionsUrl",
        battery.disassembly_instructions_url.as_deref(),
    ));
    errors
}
