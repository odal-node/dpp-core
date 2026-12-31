//! The figures the model cannot hold: a number that is not finite, and a cycle
//! lifetime below the model's minimum of 1.

use dpp_domain::{BatteryData, DynamicPerformance, StateOfHealth};
use serde_json::json;

use super::common::{battery, passport_with};
use super::omission::{is_emitted, is_listed, omitted, project};
use crate::semantic::{AccessLevel, BatteryProjection};

const NOT_FINITE: &str = "the recorded value is not a finite number";

fn assert_not_stated(projection: &BatteryProjection, level: AccessLevel, element: &str) {
    assert_eq!(
        omitted(projection, level, element).reason,
        NOT_FINITE,
        "{element}"
    );
    assert!(!is_emitted(projection, level, element), "{element}");
}

#[test]
fn a_public_quantity_that_is_not_a_finite_number_is_not_stated() {
    type Break = fn(&mut BatteryData);
    let cases: [(&str, Break); 14] = [
        ("batteryWeight", |d| d.battery_weight_kg = Some(f64::NAN)),
        ("batteryCapacity", |d| d.nominal_capacity_ah = f64::INFINITY),
        ("renewableContentShare", |d| {
            d.renewable_content_pct = Some(f64::INFINITY);
        }),
        ("nominalVoltage", |d| d.nominal_voltage_v = f64::NAN),
        ("minimalVoltage", |d| {
            d.minimal_voltage_v = Some(f64::NEG_INFINITY);
        }),
        ("maximumVoltage", |d| d.maximum_voltage_v = Some(f64::NAN)),
        ("originalPowerCapability", |d| {
            d.original_power_capability_w = Some(f64::NAN);
        }),
        ("internalCellResistance", |d| {
            d.internal_cell_resistance_mohm = Some(f64::INFINITY);
        }),
        ("internalPackResistance", |d| {
            d.internal_pack_resistance_mohm = Some(f64::NAN);
        }),
        ("capacityExhaustionThreshold", |d| {
            d.capacity_threshold_for_exhaustion_pct = Some(f64::NAN);
        }),
        ("cycleLifeChargeCRate", |d| {
            d.cycle_life_test_c_rate = Some(f64::INFINITY);
        }),
        ("initialRoundTripEnergyEfficiency", |d| {
            d.initial_round_trip_efficiency_pct = Some(f64::NAN);
        }),
        ("roundTripEfficiencyAtHalfCycleLife", |d| {
            d.round_trip_efficiency_at_half_cycle_life_pct = Some(f64::INFINITY);
        }),
        // A bound of the range a voltage is stated at is a quantity of its own.
        ("nominalVoltage", |d| {
            d.voltage_temperature_range.as_mut().expect("a range").min_c = f64::NAN;
        }),
    ];
    for (element, break_it) in cases {
        let mut data = battery("ev");
        break_it(&mut data);
        let projection = project(&passport_with(data));
        assert_not_stated(&projection, AccessLevel::Pub, element);
    }
}

#[test]
fn a_power_limit_that_is_not_a_finite_number_is_not_stated() {
    let mut data = battery("ev");
    data.power_limit_min_w = Some(f64::NAN);
    data.power_limit_max_w = Some(f64::INFINITY);
    assert_not_stated(
        &project(&passport_with(data)),
        AccessLevel::Pub,
        "powerLimit",
    );

    // A finite limit beside a non-finite one is still stated, and the other is not
    // turned into a bound it never was.
    let mut data = battery("ev");
    data.power_limit_min_w = Some(f64::NAN);
    let projection = project(&passport_with(data));
    let limits = projection.documents[&AccessLevel::Pub]["powerLimit"]
        .as_array()
        .expect("the finite limit is stated");
    assert_eq!(limits.len(), 1);
    assert_eq!(limits[0]["value"], json!(700.0));

    let mut data = battery("ev");
    data.power_temperature_range
        .as_mut()
        .expect("a range")
        .max_c = f64::INFINITY;
    assert_not_stated(
        &project(&passport_with(data)),
        AccessLevel::Pub,
        "powerLimit",
    );
}

#[test]
fn a_restricted_quantity_that_is_not_a_finite_number_is_not_stated() {
    type Break = fn(&mut DynamicPerformance);
    let cases: [(&str, Break); 8] = [
        ("ratedCapacity", |p| p.rated_capacity_ah = Some(f64::NAN)),
        ("capacityFade", |p| p.capacity_fade_pct = Some(f64::NAN)),
        ("powerCapability", |p| p.power_w = Some(f64::INFINITY)),
        ("powerFade", |p| p.power_fade_pct = Some(f64::INFINITY)),
        ("internalResistance", |p| {
            p.internal_resistance_mohm = Some(f64::NAN);
        }),
        ("internalResistanceIncrease", |p| {
            p.internal_resistance_increase_pct = Some(f64::NAN);
        }),
        ("roundTripEnergyEfficiency", |p| {
            p.round_trip_efficiency_pct = Some(f64::INFINITY);
        }),
        ("roundTripEnergyEfficiencyFade", |p| {
            p.round_trip_efficiency_fade_pct = Some(f64::NAN);
        }),
    ];
    for (element, break_it) in cases {
        let mut data = battery("ev");
        break_it(
            data.dynamic_performance
                .as_deref_mut()
                .expect("performance"),
        );
        let projection = project(&passport_with(data));
        assert_not_stated(&projection, AccessLevel::Res3, element);
    }
}

#[test]
fn a_state_of_health_figure_that_is_not_a_finite_number_is_not_stated() {
    let mut data = battery("ev");
    data.state_of_health = Some(Box::new(StateOfHealth::ElectricVehicle {
        soce_pct: f64::NAN,
    }));
    assert_not_stated(
        &project(&passport_with(data)),
        AccessLevel::Res3,
        "stateOfCertifiedEnergy",
    );

    let mut data = battery("industrial");
    data.state_of_health = Some(Box::new(StateOfHealth::StationaryOrLmt {
        remaining_capacity_pct: Some(91.0),
        remaining_capacity_ah: None,
        remaining_power_capability_pct: Some(88.0),
        remaining_power_capability_w: None,
        remaining_round_trip_efficiency_pct: Some(f64::INFINITY),
        self_discharge_rate_pct_per_month: Some(1.2),
        self_discharge_rate_series: None,
        ohmic_resistance_mohm: Some(f64::NAN),
    }));
    let projection = project(&passport_with(data));
    assert_not_stated(
        &projection,
        AccessLevel::Res3,
        "remainingRoundTripEfficiency",
    );
    assert_not_stated(&projection, AccessLevel::Res3, "ohmicResistance");
}

#[test]
fn a_zero_cycle_lifetime_is_not_stated_and_a_positive_one_is() {
    const ZERO: &str = "the expected lifetime in cycles is zero, and the model's minimum is 1";

    let mut data = battery("ev");
    data.expected_lifetime_cycles = Some(0);
    data.dynamic_performance
        .as_deref_mut()
        .expect("performance")
        .expected_lifetime_cycles = Some(0);
    let projection = project(&passport_with(data));
    for (level, element) in [
        (AccessLevel::Pub, "expectedLifetimeCycles"),
        (AccessLevel::Res3, "expectedLifetimeCyclesRest"),
    ] {
        assert_eq!(
            omitted(&projection, level, element).reason,
            ZERO,
            "{element}"
        );
        assert!(!is_emitted(&projection, level, element), "{element}");
    }

    let mut data = battery("ev");
    data.expected_lifetime_cycles = Some(1);
    data.dynamic_performance
        .as_deref_mut()
        .expect("performance")
        .expected_lifetime_cycles = Some(2800);
    let projection = project(&passport_with(data));
    assert_eq!(
        projection.documents[&AccessLevel::Pub]["expectedLifetimeCycles"],
        json!(1)
    );
    assert_eq!(
        projection.documents[&AccessLevel::Res3]["expectedLifetimeCyclesRest"],
        json!(2800)
    );
    for (level, element) in [
        (AccessLevel::Pub, "expectedLifetimeCycles"),
        (AccessLevel::Res3, "expectedLifetimeCyclesRest"),
    ] {
        assert!(!is_listed(&projection, level, element), "{element}");
    }
}
