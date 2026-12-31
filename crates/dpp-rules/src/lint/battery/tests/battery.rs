//! Tests of the `battery` module.

use super::super::super::LintSeverity;
use super::super::*;

fn base_input() -> BatteryLintInput<'static> {
    BatteryLintInput {
        nominal_voltage_v: 3.7,
        nominal_capacity_ah: 10.0,
        rated_energy_wh: Some(37.0),
        rated_capacity_kwh: Some(0.037),
        operating_temp_min_c: Some(-20.0),
        operating_temp_max_c: Some(60.0),
        manufacturing_date_unix: Some(1_000),
        as_of_unix: 2_000,
        cathode_material_pct: &[],
        anode_material_pct: &[],
        electrolyte_material_pct: &[],
        chemistries_as_text: &[],
    }
}

// ── energy_capacity_mismatch ────────────────────────────────────────────

#[test]
fn energy_capacity_within_tolerance_passes() {
    assert!(energy_capacity_mismatch(&base_input()).is_none());
}

#[test]
fn energy_capacity_far_off_triggers() {
    let mut input = base_input();
    input.rated_energy_wh = Some(200.0); // 37.0 expected, way off
    let finding = energy_capacity_mismatch(&input).unwrap();
    assert_eq!(finding.code, "battery.energy_capacity_mismatch");
    assert_eq!(finding.severity, LintSeverity::Notice);
}

// ── rated_capacity_kwh_wh_mismatch ──────────────────────────────────────

#[test]
fn capacity_unit_consistent_passes() {
    assert!(rated_capacity_kwh_wh_mismatch(&base_input()).is_none());
}

#[test]
fn capacity_unit_mismatch_triggers() {
    let mut input = base_input();
    input.rated_capacity_kwh = Some(1.0); // 1000 Wh expected, declared 37 Wh
    let finding = rated_capacity_kwh_wh_mismatch(&input).unwrap();
    assert_eq!(finding.code, "battery.rated_capacity_kwh_wh_mismatch");
    assert_eq!(finding.severity, LintSeverity::Warning);
}

// ── material_composition_sums ───────────────────────────────────────────

#[test]
fn material_sums_near_100_pass() {
    let mut input = base_input();
    input.cathode_material_pct = &[60.0, 40.0];
    assert!(material_composition_sums(&input).is_empty());
}

#[test]
fn material_sum_off_triggers() {
    let mut input = base_input();
    input.cathode_material_pct = &[60.0, 20.0]; // sums to 80
    let findings = material_composition_sums(&input);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].field, "cathodeMaterial");
}

#[test]
fn empty_material_lists_never_trigger() {
    assert!(material_composition_sums(&base_input()).is_empty());
}

// ── manufacturing_date_in_future ────────────────────────────────────────

#[test]
fn manufacturing_date_in_past_passes() {
    assert!(manufacturing_date_in_future(&base_input()).is_none());
}

#[test]
fn manufacturing_date_in_future_triggers() {
    let mut input = base_input();
    input.manufacturing_date_unix = Some(3_000); // as_of is 2_000
    let finding = manufacturing_date_in_future(&input).unwrap();
    assert_eq!(finding.code, "battery.manufacturing_date_in_future");
}

// ── operating_temp_absurd_range ─────────────────────────────────────────

#[test]
fn plausible_temp_range_passes() {
    assert!(operating_temp_absurd_range(&base_input()).is_empty());
}

#[test]
fn absurd_temp_range_triggers_both_bounds() {
    let mut input = base_input();
    input.operating_temp_min_c = Some(-200.0);
    input.operating_temp_max_c = Some(500.0);
    let findings = operating_temp_absurd_range(&input);
    assert_eq!(findings.len(), 2);
}

// ── chemistry_text_for_a_listed_one ─────────────────────────────────────

/// Only a text that reads like a listed chemistry is asked about, and the question names its code.
#[test]
fn a_chemistry_written_another_way_is_asked_about() {
    let input = BatteryLintInput {
        chemistries_as_text: &["solid-state", "Ni-MH", "lithium-sulfur"],
        ..base_input()
    };
    let findings = chemistry_text_for_a_listed_one(&input);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("'Ni-MH'"));
    assert!(findings[0].message.contains("'nickelMetalHydride'"));
}

// ── lint_battery aggregator ─────────────────────────────────────────────

#[test]
fn clean_input_produces_no_findings() {
    assert!(lint_battery(&base_input()).is_empty());
}

/// Every lint is in the pack: a battery that trips each of them gets each finding.
#[test]
fn a_battery_that_trips_every_lint_gets_every_finding() {
    let input = BatteryLintInput {
        rated_energy_wh: Some(200.0),
        operating_temp_min_c: Some(-61.0),
        operating_temp_max_c: Some(151.0),
        manufacturing_date_unix: Some(3_000),
        cathode_material_pct: &[50.0],
        chemistries_as_text: &["LiFePO4"],
        ..base_input()
    };
    let findings: alloc::vec::Vec<_> = lint_battery(&input)
        .iter()
        .map(|finding| (finding.code, finding.field))
        .collect();
    assert_eq!(
        findings,
        [
            ("battery.energy_capacity_mismatch", "ratedEnergyWh"),
            ("battery.rated_capacity_kwh_wh_mismatch", "ratedCapacityKwh"),
            ("battery.material_composition_sum", "cathodeMaterial"),
            ("battery.manufacturing_date_in_future", "manufacturingDate"),
            (
                "battery.operating_temp_range_implausible",
                "operatingTempMinC"
            ),
            (
                "battery.operating_temp_range_implausible",
                "operatingTempMaxC"
            ),
            (
                "battery.chemistry_text_for_a_listed_one",
                "batteryChemistry"
            ),
        ]
    );
}

// ── where each tolerance ends ───────────────────────────────────────────

/// 3.7 V times 10 Ah is 37 Wh, and a fifth of that is 7.4 Wh.
#[test]
fn a_rated_energy_may_be_a_fifth_away_from_volts_times_ampere_hours() {
    for (declared, flagged) in [(44.3, false), (44.5, true), (29.7, false), (29.5, true)] {
        let mut input = base_input();
        input.rated_energy_wh = Some(declared);
        assert_eq!(
            energy_capacity_mismatch(&input).is_some(),
            flagged,
            "{declared}"
        );
    }
}

/// 0.1 kWh is 100 Wh, and a twentieth of that is 5 Wh.
#[test]
fn a_capacity_in_kilowatt_hours_may_be_a_twentieth_away_from_the_watt_hours() {
    for (declared, flagged) in [(104.9, false), (105.1, true), (95.1, false), (94.9, true)] {
        let mut input = base_input();
        input.rated_capacity_kwh = Some(0.1);
        input.rated_energy_wh = Some(declared);
        assert_eq!(
            rated_capacity_kwh_wh_mismatch(&input).is_some(),
            flagged,
            "{declared}"
        );
    }
}

/// With no real figure on one side there is nothing to compare.
#[test]
fn a_figure_that_is_no_number_or_nothing_is_not_compared() {
    for (energy, voltage, kwh) in [
        (f64::NAN, 3.7, 1.0),
        (f64::INFINITY, 3.7, 1.0),
        (200.0, f64::INFINITY, f64::INFINITY),
        (200.0, f64::NAN, f64::NAN),
        (200.0, 0.0, 0.0),
    ] {
        let mut input = base_input();
        input.rated_energy_wh = Some(energy);
        input.nominal_voltage_v = voltage;
        input.rated_capacity_kwh = Some(kwh);
        let case = (energy, voltage, kwh);
        assert!(energy_capacity_mismatch(&input).is_none(), "{case:?}");
        assert!(rated_capacity_kwh_wh_mismatch(&input).is_none(), "{case:?}");
    }
}

#[test]
fn the_ends_of_the_plausible_temperature_range_are_plausible() {
    let mut input = base_input();
    input.operating_temp_min_c = Some(-60.0);
    input.operating_temp_max_c = Some(150.0);
    assert!(operating_temp_absurd_range(&input).is_empty());
}
