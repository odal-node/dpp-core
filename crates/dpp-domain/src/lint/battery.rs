//! The plausibility checks of a battery's data.

use chrono::{DateTime, Utc};

use super::convert::convert;
use crate::plausibility::LintFinding;
use crate::product_group::{BatteryChemistry, BatteryData};

pub(super) fn lint_battery(b: &BatteryData, as_of: DateTime<Utc>) -> Vec<LintFinding> {
    let cathode: Vec<f64> = b
        .cathode_material
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|m| m.weight_pct)
        .collect();
    let anode: Vec<f64> = b
        .anode_material
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|m| m.weight_pct)
        .collect();
    let electrolyte: Vec<f64> = b
        .electrolyte_material
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|m| m.weight_pct)
        .collect();
    // The text of a passport from before v3.0.0 had no code to use, so it is not asked about.
    let chemistries_as_text: Vec<&str> = match b.battery_chemistry.earlier_text() {
        Some(_) => Vec::new(),
        None => b
            .battery_chemistry
            .as_slice()
            .iter()
            .filter(|chemistry| matches!(chemistry, BatteryChemistry::Other(_)))
            .map(BatteryChemistry::code)
            .collect(),
    };
    let input = dpp_rules::lint::battery::BatteryLintInput {
        nominal_voltage_v: b.nominal_voltage_v,
        nominal_capacity_ah: b.nominal_capacity_ah,
        rated_energy_wh: b.rated_energy_wh,
        rated_capacity_kwh: b.rated_capacity_kwh,
        operating_temp_min_c: b.operating_temp_min_c,
        operating_temp_max_c: b.operating_temp_max_c,
        manufacturing_date_unix: b.manufacturing_date.map(|d| d.timestamp()),
        as_of_unix: as_of.timestamp(),
        cathode_material_pct: &cathode,
        anode_material_pct: &anode,
        electrolyte_material_pct: &electrolyte,
        chemistries_as_text: &chemistries_as_text,
    };
    dpp_rules::lint::battery::lint_battery(&input)
        .into_iter()
        .map(convert)
        .collect()
}
