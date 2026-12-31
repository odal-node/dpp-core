//! The state and usage values of one battery, as the model states them: the dated
//! self-discharge rates, the measured remaining capacity and power, the two cycle counts
//! and the two histograms.

use dpp_domain::{BatteryData, SelfDischargeReading, SelfDischargeUnit};
use serde_json::{Value, json};

use super::common::{battery, passport_with, with_field, with_fields};
use super::omission::{is_emitted, omitted, project};
use crate::semantic::{AccessLevel, BatteryProjection};

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";

fn res3<'a>(projection: &'a BatteryProjection, key: &str) -> &'a Value {
    projection.documents[&AccessLevel::Res3]
        .get(key)
        .unwrap_or_else(|| panic!("`{key}` is missing from the res3 document"))
}

fn stationary(members: &Value) -> Value {
    let mut health = json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 91.0,
        "selfDischargeRatePctPerMonth": 1.2
    });
    for (key, member) in members.as_object().expect("members are an object") {
        health[key] = member.clone();
    }
    health
}

fn percent(value: f64) -> Value {
    json!({ "unit": format!("{CORE}measurement-unit#percent"), "value": value })
}

#[test]
fn the_series_is_emitted_in_time_order_in_percent_per_year_with_the_newest_time() {
    for category in ["industrial", "lmt"] {
        // The fixture states the later rate first, per year, and the earlier one per month.
        let projection = project(&passport_with(battery(category)));
        let set = res3(&projection, "selfDischargingRateSet");
        assert_eq!(set["recordedTime"], json!("2026-09-01T08:30:00Z"));
        assert_eq!(
            set["selfDischargingRate"],
            json!([percent(0.75 * 12.0), percent(10.5)])
        );
        assert!(
            !projection
                .omitted
                .iter()
                .any(|o| o.element == "selfDischargingRateSet")
        );
    }
}

#[test]
fn a_rate_per_month_is_twelve_times_a_rate_per_year_and_a_rate_per_year_is_as_stated() {
    let health = stationary(&json!({
        "selfDischargeRateSeries": [
            { "recordedAt": "2026-01-01T00:00:00Z", "value": 1.0, "unit": "percentPerMonth" },
            { "recordedAt": "2026-02-01T00:00:00Z", "value": 12.0, "unit": "percentPerYear" },
            { "recordedAt": "2026-03-01T00:00:00Z", "value": 0.0, "unit": "percentPerMonth" }
        ]
    }));
    let projection = project(&passport_with(with_field("lmt", "stateOfHealth", health)));
    assert_eq!(
        res3(&projection, "selfDischargingRateSet")["selfDischargingRate"],
        json!([percent(12.0), percent(12.0), percent(0.0)])
    );
}

#[test]
fn rates_of_one_moment_keep_the_order_they_were_stored_in() {
    let health = stationary(&json!({
        "selfDischargeRateSeries": [
            { "recordedAt": "2026-05-01T00:00:00Z", "value": 3.0, "unit": "percentPerYear" },
            { "recordedAt": "2026-01-01T00:00:00Z", "value": 1.0, "unit": "percentPerYear" },
            { "recordedAt": "2026-05-01T00:00:00Z", "value": 2.0, "unit": "percentPerYear" }
        ]
    }));
    let projection = project(&passport_with(with_field("lmt", "stateOfHealth", health)));
    let set = res3(&projection, "selfDischargingRateSet");
    assert_eq!(set["recordedTime"], json!("2026-05-01T00:00:00Z"));
    assert_eq!(
        set["selfDischargingRate"],
        json!([percent(1.0), percent(3.0), percent(2.0)])
    );
}

#[test]
fn a_rate_is_stated_at_the_instant_it_was_measured_in_utc() {
    let health = stationary(&json!({
        "selfDischargeRateSeries": [
            { "recordedAt": "2026-09-01T10:30:00+02:00", "value": 1.0, "unit": "percentPerYear" }
        ]
    }));
    let projection = project(&passport_with(with_field("lmt", "stateOfHealth", health)));
    assert_eq!(
        res3(&projection, "selfDischargingRateSet")["recordedTime"],
        json!("2026-09-01T08:30:00Z")
    );
}

#[test]
fn a_series_with_a_rate_that_does_not_convert_is_not_stated_at_all() {
    let at = |text: &str| {
        chrono::DateTime::parse_from_rfc3339(text)
            .expect("a time")
            .to_utc()
    };
    // Twelve times the later rate overflows. Stating the rest would leave a hole in the
    // evolution it describes, so the set is left out whole, with the not-finite reason.
    for series in [
        vec![
            SelfDischargeReading::new(
                at("2026-01-01T00:00:00Z"),
                2.0,
                SelfDischargeUnit::PercentPerYear,
            ),
            SelfDischargeReading::new(
                at("2026-02-01T00:00:00Z"),
                f64::MAX,
                SelfDischargeUnit::PercentPerMonth,
            ),
        ],
        vec![SelfDischargeReading::new(
            at("2026-02-01T00:00:00Z"),
            f64::MAX,
            SelfDischargeUnit::PercentPerMonth,
        )],
        vec![
            SelfDischargeReading::new(
                at("2026-02-01T00:00:00Z"),
                f64::NAN,
                SelfDischargeUnit::PercentPerYear,
            ),
            SelfDischargeReading::new(
                at("2026-03-01T00:00:00Z"),
                1.0,
                SelfDischargeUnit::PercentPerYear,
            ),
        ],
    ] {
        let mut data: BatteryData = battery("lmt");
        if let Some(dpp_domain::StateOfHealth::StationaryOrLmt {
            self_discharge_rate_series,
            ..
        }) = data.state_of_health.as_deref_mut()
        {
            *self_discharge_rate_series = Some(series);
        }
        let projection = project(&passport_with(data));
        assert_eq!(
            omitted(&projection, AccessLevel::Res3, "selfDischargingRateSet").reason,
            "the recorded value is not a finite number"
        );
        assert!(!is_emitted(
            &projection,
            AccessLevel::Res3,
            "selfDischargingRateSet"
        ));
    }
}

#[test]
fn the_current_rate_is_not_turned_into_a_series() {
    let health = stationary(&json!({ "selfDischargeRatePctPerMonth": 1.2 }));
    let projection = project(&passport_with(with_field("lmt", "stateOfHealth", health)));
    assert!(!is_emitted(
        &projection,
        AccessLevel::Res3,
        "selfDischargingRateSet"
    ));
}

#[test]
fn the_measured_remaining_capacity_and_power_are_emitted_in_their_units() {
    for category in ["industrial", "lmt"] {
        let projection = project(&passport_with(battery(category)));
        assert_eq!(
            res3(&projection, "remainingCapacity"),
            &json!({ "unit": format!("{CORE}measurement-unit#ampereHour"), "value": 88.5 })
        );
        assert_eq!(
            res3(&projection, "remainingPowerCapability"),
            &json!({ "unit": format!("{CORE}measurement-unit#watt"), "value": 3100.0 })
        );
    }
}

#[test]
fn the_remaining_values_are_never_computed_from_the_percentages_or_the_rated_figures() {
    // The record holds a rated capacity and a percentage, from which an ampere-hour figure
    // could be made. None is.
    let health = stationary(&json!({ "remainingPowerCapabilityPct": 88.0 }));
    let projection = project(&passport_with(with_fields(
        "lmt",
        json!({
            "stateOfHealth": health,
            "nominalCapacityAh": 100.0,
            "originalPowerCapabilityW": 4000.0
        }),
    )));
    for element in ["remainingCapacity", "remainingPowerCapability"] {
        assert!(
            !is_emitted(&projection, AccessLevel::Res3, element),
            "{element}"
        );
    }
}

#[test]
fn a_remaining_value_that_is_not_a_finite_number_is_not_stated() {
    let mut data = battery("lmt");
    if let Some(dpp_domain::StateOfHealth::StationaryOrLmt {
        remaining_capacity_ah,
        remaining_power_capability_w,
        ..
    }) = data.state_of_health.as_deref_mut()
    {
        *remaining_capacity_ah = Some(f64::NAN);
        *remaining_power_capability_w = Some(f64::INFINITY);
    }
    let projection = project(&passport_with(data));
    for element in ["remainingCapacity", "remainingPowerCapability"] {
        assert_eq!(
            omitted(&projection, AccessLevel::Res3, element).reason,
            "the recorded value is not a finite number",
            "{element}"
        );
    }
}

#[test]
fn the_electric_vehicle_subgroup_states_none_of_the_stationary_values() {
    let projection = project(&passport_with(battery("ev")));
    for element in [
        "remainingCapacity",
        "remainingPowerCapability",
        "selfDischargingRateSet",
    ] {
        assert!(
            !projection.documents[&AccessLevel::Res3]
                .as_object()
                .is_some_and(|document| document.contains_key(element)),
            "{element}"
        );
    }
}

#[test]
fn each_cycle_count_is_the_models_one_element_array() {
    let projection = project(&passport_with(battery("ev")));
    assert_eq!(res3(&projection, "numberOfChargingCycles"), &json!([420]));
    assert_eq!(
        res3(&projection, "numberOfDischargingCycles"),
        &json!([409])
    );

    // A count of zero is a count: the model's minimum for each is zero.
    let data = with_field(
        "ev",
        "usageHistory",
        json!({ "chargingCycles": 0, "dischargingCycles": 0 }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(res3(&projection, "numberOfChargingCycles"), &json!([0]));
    assert_eq!(res3(&projection, "numberOfDischargingCycles"), &json!([0]));
}

#[test]
fn the_full_cycle_count_is_neither_split_nor_taken_for_either_count() {
    let data = with_field(
        "ev",
        "usageHistory",
        json!({ "chargeDischargeCycles": 412 }),
    );
    let projection = project(&passport_with(data));
    for element in ["numberOfChargingCycles", "numberOfDischargingCycles"] {
        assert!(
            !is_emitted(&projection, AccessLevel::Res3, element),
            "{element}"
        );
    }
}

#[test]
fn the_temperature_histogram_is_the_models_environmental_set_with_the_temperature() {
    let projection = project(&passport_with(battery("ev")));
    assert_eq!(
        res3(&projection, "environmentalConditionHistogramSet"),
        &json!({
            "environmentalConditionHistogram": [{
                "observedCharacteristic": format!("{CORE}observed-characteristic#temperature"),
                "binRangeUnit": format!("{CORE}measurement-unit#degreeCelsius"),
                "binValueUnit": format!("{CORE}measurement-unit#hour"),
                "bin": [
                    { "lowerBound": -20.0, "upperBound": 0.0, "binValue": 12.5 },
                    { "lowerBound": 0.0, "upperBound": 60.0, "binValue": 4410.25 }
                ]
            }]
        })
    );
}

#[test]
fn the_state_of_charge_histogram_is_a_one_element_array_of_the_models_histogram() {
    let projection = project(&passport_with(battery("ev")));
    assert_eq!(
        res3(&projection, "stateOfChargeHistogram"),
        &json!([{
            "binRangeUnit": format!("{CORE}measurement-unit#percent"),
            "binValueUnit": format!("{CORE}measurement-unit#percent"),
            "bin": [
                { "lowerBound": 0.0, "upperBound": 50.0, "binValue": 35.0 },
                { "lowerBound": 50.0, "upperBound": 100.0, "binValue": 65.0 }
            ]
        }])
    );
}

#[test]
fn the_units_of_a_histogram_map_to_the_models_concepts_and_the_bins_are_as_recorded() {
    // The range unit is the key's own, and the value unit is the recorder's.
    for (key, range, range_notation) in [
        ("temperatureHistogram", "celsius", "degreeCelsius"),
        ("temperatureHistogram", "degreeCelsius", "degreeCelsius"),
        ("stateOfChargeHistogram", "percent", "percent"),
    ] {
        for (value, value_notation) in [("hours", "hour"), ("hour", "hour"), ("percent", "percent")]
        {
            let histogram = json!({
                "rangeUnit": range,
                "valueUnit": value,
                // Reversed and overlapping bounds are stated as they were recorded.
                "bins": [
                    { "lowerBound": 10.0, "upperBound": 0.0, "value": 1.0 },
                    { "lowerBound": -5.0, "upperBound": 5.0, "value": 0.0 }
                ]
            });
            let data = with_field("ev", "usageHistory", json!({ key: histogram }));
            let projection = project(&passport_with(data));
            let bins = json!([
                { "lowerBound": 10.0, "upperBound": 0.0, "binValue": 1.0 },
                { "lowerBound": -5.0, "upperBound": 5.0, "binValue": 0.0 }
            ]);
            let range_unit = format!("{CORE}measurement-unit#{range_notation}");
            let value_unit = format!("{CORE}measurement-unit#{value_notation}");
            let stated = if key == "temperatureHistogram" {
                json!({
                    "environmentalConditionHistogram": [{
                        "observedCharacteristic":
                            format!("{CORE}observed-characteristic#temperature"),
                        "binRangeUnit": range_unit,
                        "binValueUnit": value_unit,
                        "bin": bins
                    }]
                })
            } else {
                json!([{
                    "binRangeUnit": range_unit,
                    "binValueUnit": value_unit,
                    "bin": bins
                }])
            };
            let element = if key == "temperatureHistogram" {
                "environmentalConditionHistogramSet"
            } else {
                "stateOfChargeHistogram"
            };
            assert_eq!(res3(&projection, element), &stated, "{key} {value}");
        }
    }
}

#[test]
fn a_histogram_is_not_made_from_the_dated_readings() {
    let data = with_field(
        "ev",
        "usageHistory",
        json!({
            "operatingConditions": [
                { "recordedAt": "2026-06-01T00:00:00Z", "temperatureC": 21.5 }
            ],
            "stateOfCharge": [
                { "recordedAt": "2026-06-01T00:00:00Z", "stateOfChargePct": 80.0 }
            ]
        }),
    );
    let projection = project(&passport_with(data));
    for element in [
        "environmentalConditionHistogramSet",
        "stateOfChargeHistogram",
    ] {
        assert!(
            !is_emitted(&projection, AccessLevel::Res3, element),
            "{element}"
        );
    }
}
