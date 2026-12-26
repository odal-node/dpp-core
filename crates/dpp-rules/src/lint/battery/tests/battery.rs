//! Tests of the `battery` module.

use super::super::super::LintSeverity;
use super::super::*;

fn base_input() -> BatteryLintInput<'static> {
    BatteryLintInput {
        nominal_voltage_v: 3.7,
        nominal_capacity_ah: 10.0,
        rated_energy_wh: Some(37.0),
        rated_capacity_kwh: Some(0.037),
        remaining_capacity_pct: Some(71.0),
        remaining_capacity_ah: Some(7.1),
        capacity_fade_pct: Some(29.0),
        rated_capacity_ah: Some(10.0),
        operating_temp_min_c: Some(-20.0),
        operating_temp_max_c: Some(60.0),
        manufacturing_date_unix: Some(1_000),
        as_of_unix: 2_000,
        cathode_material_pct: &[],
        anode_material_pct: &[],
        electrolyte_material_pct: &[],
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

/// A battery that states its energy in kilowatt-hours alone is compared as well.
#[test]
fn energy_in_kwh_alone_is_compared_with_voltage_and_charge() {
    let mut input = base_input();
    input.rated_energy_wh = None;
    assert!(energy_capacity_mismatch(&input).is_none());
    input.rated_capacity_kwh = Some(0.074); // twice the 37 Wh of 3.7 V × 10 Ah
    let finding = energy_capacity_mismatch(&input).unwrap();
    assert_eq!(finding.field, "ratedCapacityKwh");
    assert!(finding.message.contains("74.0 Wh"), "{}", finding.message);
    input.rated_capacity_kwh = None;
    assert!(energy_capacity_mismatch(&input).is_none());
}

/// Where both energies are stated, one wrong value gives one finding per comparison, and
/// the kilowatt-hours are not compared with the voltage a second time.
#[test]
fn the_watt_hours_come_first() {
    let mut input = base_input();
    input.rated_capacity_kwh = Some(0.074);
    assert!(energy_capacity_mismatch(&input).is_none());
    assert_eq!(lint_battery(&input).len(), 1);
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

// ── remaining capacity ──────────────────────────────────────────────────

#[test]
fn a_remaining_capacity_that_fits_raises_nothing() {
    let mut input = base_input();
    assert!(lint_battery(&input).is_empty());
    // The edge of the tolerance is still inside it.
    input.remaining_capacity_pct = Some(76.0);
    assert!(lint_battery(&input).is_empty());
    // So it is where the share cannot be computed exactly: 7.02 of 10 Ah is 70.2%, and the
    // difference comes out as 5.000000000000014.
    input.remaining_capacity_ah = Some(7.02);
    input.remaining_capacity_pct = Some(75.2);
    assert!(remaining_capacity_ah_mismatch(&input).is_none());
    input.remaining_capacity_pct = Some(75.3);
    assert!(remaining_capacity_ah_mismatch(&input).is_some());
}

/// A used battery whose rated capacity was measured on the same day: 7.1 Ah are all it has.
#[test]
fn a_rated_capacity_measured_now_raises_nothing() {
    let mut input = base_input();
    input.rated_capacity_ah = Some(7.1);
    assert!(lint_battery(&input).is_empty());
    input.remaining_capacity_ah = Some(7.4);
    assert!(lint_battery(&input).is_empty());
    // It is neither 71% nor all of it.
    input.remaining_capacity_ah = Some(6.0);
    let finding = remaining_capacity_ah_mismatch(&input).unwrap();
    assert_eq!(finding.field, "stateOfHealth.remainingCapacityPct");
}

#[test]
fn a_remaining_capacity_typed_over_contradicts_both() {
    let mut input = base_input();
    input.remaining_capacity_pct = Some(94.0);
    let fade = remaining_capacity_fade_mismatch(&input).unwrap();
    assert_eq!(fade.code, "battery.remaining_capacity_fade_mismatch");
    assert_eq!(fade.severity, LintSeverity::Notice);
    assert!(
        fade.message
            .contains("remainingCapacityPct and capacityFadePct")
    );
    let charge = remaining_capacity_ah_mismatch(&input).unwrap();
    assert_eq!(charge.code, "battery.remaining_capacity_ah_mismatch");
    assert_eq!(charge.severity, LintSeverity::Notice);
    assert!(charge.message.contains("ratedCapacityAh"));
    assert_eq!(lint_battery(&input).len(), 2);
    // The values are of one battery, and more people may read a finding.
    for finding in [fade, charge] {
        let without_the_whole = finding.message.replace("100%", "");
        let mut rest = without_the_whole.chars();
        assert!(!rest.any(|one| one.is_ascii_digit()), "{}", finding.message);
    }
}

/// A nominal capacity is another amount, and no act says what share of it is left.
#[test]
fn the_nominal_capacity_does_not_stand_in_for_the_rated_one() {
    let mut input = base_input();
    input.rated_capacity_ah = Some(7.6); // 7.1 Ah is 93% of it, and 71% of the nominal 10 Ah
    input.remaining_capacity_pct = Some(93.0);
    assert!(remaining_capacity_ah_mismatch(&input).is_none());
    input.remaining_capacity_pct = Some(71.0);
    assert!(remaining_capacity_ah_mismatch(&input).is_some());
    input.rated_capacity_ah = None;
    input.remaining_capacity_pct = Some(93.0);
    assert!(remaining_capacity_ah_mismatch(&input).is_none());
}

/// Neither value is owed by every battery, and what is not stated contradicts nothing.
#[test]
fn a_value_that_is_not_stated_raises_nothing() {
    let changes: [fn(&mut BatteryLintInput<'_>); 3] = [
        |input| input.remaining_capacity_pct = None,
        |input| (input.capacity_fade_pct, input.remaining_capacity_ah) = (None, None),
        |input| (input.capacity_fade_pct, input.remaining_capacity_ah) = (Some(f64::NAN), None),
    ];
    for change in changes {
        let mut input = base_input();
        input.remaining_capacity_pct = Some(94.0);
        change(&mut input);
        assert!(lint_battery(&input).is_empty());
    }
    let mut input = base_input();
    input.rated_capacity_ah = Some(0.0);
    assert!(remaining_capacity_ah_mismatch(&input).is_none());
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

/// A deviation of exactly the tolerance is inside it, although it comes out as
/// 20.000000000000007% of 3.6 V times 5 Ah, and as 5.000000000000004% of 1 Wh.
#[test]
fn a_rounding_error_at_the_edge_of_a_tolerance_is_no_reason_to_ask() {
    let mut input = base_input();
    input.nominal_voltage_v = 3.6;
    input.nominal_capacity_ah = 5.0;
    for (wh, kwh) in [(Some(21.6), None), (None, Some(0.0216))] {
        input.rated_energy_wh = wh;
        input.rated_capacity_kwh = kwh;
        assert!(energy_capacity_mismatch(&input).is_none(), "{wh:?} {kwh:?}");
    }
    input.rated_capacity_kwh = Some(0.001);
    for wh in [1.05, 0.95] {
        input.rated_energy_wh = Some(wh);
        assert!(rated_capacity_kwh_wh_mismatch(&input).is_none(), "{wh}");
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
