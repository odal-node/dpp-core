//! The plausibility checks of a battery's data.

use chrono::{DateTime, Utc};

use super::convert::convert;
use crate::plausibility::LintFinding;
use crate::product_group::{BatteryData, StateOfHealth};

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
    let (remaining_capacity_pct, remaining_capacity_ah) = match b.state_of_health.as_deref() {
        Some(StateOfHealth::StationaryOrLmt {
            remaining_capacity_pct,
            remaining_capacity_ah,
            ..
        }) => (Some(*remaining_capacity_pct), *remaining_capacity_ah),
        Some(StateOfHealth::ElectricVehicle { .. }) | None => (None, None),
    };
    let measured = b.dynamic_performance.as_deref();
    let input = dpp_rules::lint::battery::BatteryLintInput {
        nominal_voltage_v: b.nominal_voltage_v,
        nominal_capacity_ah: b.nominal_capacity_ah,
        rated_energy_wh: b.rated_energy_wh,
        rated_capacity_kwh: b.rated_capacity_kwh,
        remaining_capacity_pct,
        remaining_capacity_ah,
        capacity_fade_pct: measured.and_then(|measured| measured.capacity_fade_pct),
        rated_capacity_ah: measured.and_then(|measured| measured.rated_capacity_ah),
        operating_temp_min_c: b.operating_temp_min_c,
        operating_temp_max_c: b.operating_temp_max_c,
        manufacturing_date_unix: b.manufacturing_date.map(|d| d.timestamp()),
        as_of_unix: as_of.timestamp(),
        cathode_material_pct: &cathode,
        anode_material_pct: &anode,
        electrolyte_material_pct: &electrolyte,
    };
    dpp_rules::lint::battery::lint_battery(&input)
        .into_iter()
        .map(convert)
        .collect()
}
