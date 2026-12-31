//! The schema and the Rust types agree on what a histogram, a count, a series of
//! self-discharge rates and a measured state value may hold.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it,
//! and the two must give one answer, except where a figure is refused by the schema and read
//! by the type, which is the safe direction.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use super::typed_values::{battery_with, schema_accepts};
use crate::product_group::{BatteryData, ExpectedLifetime, StateOfHealth, UsageHistory};

/// A histogram written as the schema words it.
fn histogram(range_unit: &str, value_unit: &str, bins: Value) -> Value {
    json!({ "rangeUnit": range_unit, "valueUnit": value_unit, "bins": bins })
}

/// A bin that holds `value` over a range of 0 to 1.
fn bin(value: Value) -> Value {
    json!({ "lowerBound": 0.0, "upperBound": 1.0, "value": value })
}

/// A battery whose usage history holds `member` at `key`, judged by the schema, and the
/// same usage history judged by the type that reads it.
fn usage_agrees(key: &str, member: &Value) {
    let usage = json!({ key: member });
    let by_schema = schema_accepts(&battery_with("usageHistory", usage.clone()));
    let by_type = serde_json::from_value::<UsageHistory>(usage).is_ok();
    assert_eq!(by_schema, by_type, "{key}: {member}");
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_histogram_holds() {
    let good = histogram("degreeCelsius", "hour", json!([bin(json!(2.5))]));
    for member in [
        json!(null),
        good.clone(),
        histogram("percent", "percent", json!([bin(json!(0))])),
        histogram("degreeCelsius", "hour", json!([])),
        histogram("degreeCelsius", "hour", json!([bin(json!(-0.1))])),
        histogram("degreeCelsius", "hour", json!([bin(json!("1"))])),
        histogram("kelvin", "hour", json!([bin(json!(1))])),
        histogram("degreeCelsius", "days", json!([bin(json!(1))])),
        histogram("DegreeCelsius", "hour", json!([bin(json!(1))])),
        // The bounds are not compared with each other, by either.
        histogram(
            "degreeCelsius",
            "hour",
            json!([{ "lowerBound": 5.0, "upperBound": -5.0, "value": 1.0 }]),
        ),
        json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour" }),
        json!({ "rangeUnit": "degreeCelsius", "bins": [bin(json!(1))] }),
        json!({ "valueUnit": "hour", "bins": [bin(json!(1))] }),
        json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": [{ "lowerBound": 0.0, "upperBound": 1.0 }] }),
        json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": [{ "upperBound": 1.0, "value": 1.0 }] }),
        json!([]),
        json!("degreeCelsius"),
    ] {
        for key in ["temperatureHistogram", "stateOfChargeHistogram"] {
            usage_agrees(key, &member);
        }
    }
    // A key the type does not know is ignored by it, as in every other object, and refused
    // by the schema: the type is the lenient side.
    let unknown = json!({ "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": [bin(json!(1))], "extra": 1 });
    let usage = json!({ "temperatureHistogram": unknown });
    assert!(!schema_accepts(&battery_with("usageHistory", usage)));
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_count_holds() {
    let counts = [
        json!(null),
        json!(0),
        json!(7),
        json!(4_294_967_295_u64),
        json!(4_294_967_296_u64),
        json!(-1),
        json!(1.5),
        json!("3"),
    ];
    for key in [
        "chargingCycles",
        "dischargingCycles",
        "chargeDischargeCycles",
    ] {
        for count in &counts {
            usage_agrees(key, count);
        }
    }

    let lifetime = |events: Value| {
        json!({
            "energyThroughputKwh": 1.0,
            "capacityThroughputAh": 1.0,
            "fullEquivalentCycles": 1.0,
            "harmfulEvents": events
        })
    };
    for count in &counts {
        let member = lifetime(json!({ "overchargeEvents": count }));
        let by_schema = schema_accepts(&battery_with("expectedLifetime", member.clone()));
        let by_type = serde_json::from_value::<ExpectedLifetime>(member).is_ok();
        assert_eq!(by_schema, by_type, "overchargeEvents: {count}");
    }
}

/// A figure that is negative is refused by the schema, which is the safe side: a
/// document that validates is one the type reads. The type reads the number as it is.
#[test]
fn a_negative_time_is_refused_by_the_schema() {
    for key in [
        "hoursAboveTemperatureRange",
        "hoursBelowTemperatureRange",
        "hoursChargingAboveTemperatureRange",
        "hoursChargingBelowTemperatureRange",
    ] {
        for (hours, accepted) in [(json!(0), true), (json!(12.5), true), (json!(-0.5), false)] {
            let member = json!({
                "energyThroughputKwh": 1.0,
                "capacityThroughputAh": 1.0,
                "fullEquivalentCycles": 1.0,
                "harmfulEvents": { key: hours }
            });
            assert_eq!(
                schema_accepts(&battery_with("expectedLifetime", member.clone())),
                accepted,
                "{key}: {hours}"
            );
            if accepted {
                assert!(serde_json::from_value::<ExpectedLifetime>(member).is_ok());
            }
        }
    }
}

/// A stationary or light-means state of health holding `members` beside the two items
/// every such set states.
fn stationary_health(members: &Value) -> Value {
    let mut health = json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 90.0,
        "selfDischargeRatePctPerMonth": 1.0,
    });
    for (key, member) in members.as_object().expect("members are an object") {
        health[key] = member.clone();
    }
    health
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_self_discharge_series_holds() {
    let reading = |at: Value, value: Value, unit: Value| json!({ "recordedAt": at, "value": value, "unit": unit });
    let when = json!("2026-03-01T08:30:00Z");
    for series in [
        json!(null),
        json!([]),
        json!([reading(when.clone(), json!(0.75), json!("percentPerMonth"))]),
        json!([
            reading(when.clone(), json!(0), json!("percentPerYear")),
            reading(
                json!("2026-09-01T08:30:00+02:00"),
                json!(10.5),
                json!("percentPerYear")
            ),
        ]),
        // The same moment twice, and a later one first: a series is as it was recorded.
        json!([
            reading(when.clone(), json!(1), json!("percentPerMonth")),
            reading(when.clone(), json!(2), json!("percentPerYear")),
        ]),
        json!([reading(when.clone(), json!(1), json!("percentPerWeek"))]),
        json!([reading(when.clone(), json!(1), json!("PercentPerMonth"))]),
        json!([reading(when.clone(), json!(1), json!(null))]),
        json!([reading(when.clone(), json!("1"), json!("percentPerMonth"))]),
        json!([reading(
            json!("2026-03-01"),
            json!(1),
            json!("percentPerMonth")
        )]),
        json!([reading(
            json!("yesterday"),
            json!(1),
            json!("percentPerMonth")
        )]),
        json!([reading(json!(null), json!(1), json!("percentPerMonth"))]),
        json!([{ "value": 1.0, "unit": "percentPerMonth" }]),
        json!([{ "recordedAt": "2026-03-01T08:30:00Z", "unit": "percentPerMonth" }]),
        json!([{ "recordedAt": "2026-03-01T08:30:00Z", "value": 1.0 }]),
        json!({}),
        json!("percentPerMonth"),
    ] {
        let health = stationary_health(&json!({ "selfDischargeRateSeries": series }));
        let by_schema = schema_accepts(&battery_with("stateOfHealth", health.clone()));
        let by_type = serde_json::from_value::<StateOfHealth>(health).is_ok();
        assert_eq!(by_schema, by_type, "{series}");
    }
}

/// The measured values and the rates are never negative. The schema says so and the type,
/// which reads any number as it does for every other figure, does not: a document that
/// validates is one the type reads, which is the direction that matters.
#[test]
fn a_negative_measured_state_value_is_refused_by_the_schema() {
    let when = json!("2026-03-01T08:30:00Z");
    for members in [
        json!({ "remainingCapacityAh": -1.0 }),
        json!({ "remainingPowerCapabilityW": -1.0 }),
        json!({ "selfDischargeRateSeries": [
            { "recordedAt": when, "value": -0.1, "unit": "percentPerMonth" }
        ] }),
    ] {
        let health = stationary_health(&members);
        assert!(!schema_accepts(&battery_with("stateOfHealth", health)));
    }
    for members in [
        json!({ "remainingCapacityAh": 0.0, "remainingPowerCapabilityW": 0 }),
        json!({ "remainingCapacityAh": 88.5, "remainingPowerCapabilityW": 3100.0 }),
        json!({ "remainingCapacityAh": null, "remainingPowerCapabilityW": null }),
    ] {
        let health = stationary_health(&members);
        assert!(schema_accepts(&battery_with(
            "stateOfHealth",
            health.clone()
        )));
        assert!(serde_json::from_value::<StateOfHealth>(health).is_ok());
    }
    let performance = |energy: Value| json!({ "remainingUsableEnergyKwh": energy });
    for (energy, accepted) in [
        (json!(0), true),
        (json!(61.5), true),
        (json!(null), true),
        (json!(-0.5), false),
        (json!("61.5"), false),
    ] {
        let by_schema = schema_accepts(&battery_with(
            "dynamicPerformance",
            performance(energy.clone()),
        ));
        let by_type = serde_json::from_value::<crate::product_group::DynamicPerformance>(
            performance(energy.clone()),
        )
        .is_ok();
        assert_eq!(by_schema, accepted, "{energy}");
        if accepted {
            assert!(by_type, "{energy}");
        }
    }
}

/// The electric-vehicle set states the state of certified energy and nothing else, so the
/// schema refuses the stationary members there.
#[test]
fn the_electric_vehicle_set_takes_none_of_the_stationary_members() {
    let health = json!({
        "parameterSet": "electricVehicle",
        "socePct": 90.0,
        "selfDischargeRateSeries": [],
    });
    assert!(!schema_accepts(&battery_with("stateOfHealth", health)));
}

/// Each histogram key states one range unit: the temperature in degrees Celsius and the
/// state of charge in percent. Both the schema and the type accept the match and refuse the
/// mismatch, at either key and with either value unit.
#[test]
fn the_schema_and_the_type_pin_each_histograms_range_unit_to_its_key() {
    let bins = json!([{ "lowerBound": 0.0, "upperBound": 10.0, "value": 1.0 }]);
    for (key, right, wrong) in [
        ("temperatureHistogram", "degreeCelsius", "percent"),
        ("stateOfChargeHistogram", "percent", "degreeCelsius"),
    ] {
        for value_unit in ["hour", "percent"] {
            for (range_unit, accepted) in [(right, true), (wrong, false), ("kelvin", false)] {
                let member = histogram(range_unit, value_unit, bins.clone());
                let usage = json!({ key: member });
                let by_schema = schema_accepts(&battery_with("usageHistory", usage.clone()));
                let by_type = serde_json::from_value::<UsageHistory>(usage).is_ok();
                assert_eq!(
                    by_schema, accepted,
                    "schema: {key} {range_unit} {value_unit}"
                );
                assert_eq!(by_type, accepted, "type: {key} {range_unit} {value_unit}");
            }
        }
    }
}

/// A count read into a 32-bit integer is refused by the schema above that integer's maximum,
/// so that a document that validates is one the type reads. The key, a path to it, and the
/// document it sits in.
#[test]
fn the_schema_and_the_type_agree_at_the_maximum_of_every_32_bit_count() {
    const MAX: u64 = u32::MAX as u64;
    let lifetime = |harmful: Value| {
        json!({
            "energyThroughputKwh": 1.0,
            "capacityThroughputAh": 1.0,
            "fullEquivalentCycles": 1.0,
            "harmfulEvents": harmful
        })
    };
    type Place = fn(Value) -> (&'static str, Value);
    let places: [(&str, Place); 7] = [
        ("commercialWarrantyPeriodMonths", |n| {
            ("commercialWarrantyPeriodMonths", n)
        }),
        ("expectedLifetimeCycles", |n| ("expectedLifetimeCycles", n)),
        ("dynamicPerformance.expectedLifetimeCycles", |n| {
            ("dynamicPerformance", json!({ "expectedLifetimeCycles": n }))
        }),
        ("usageHistory.chargeDischargeCycles", |n| {
            ("usageHistory", json!({ "chargeDischargeCycles": n }))
        }),
        ("usageHistory.chargingCycles", |n| {
            ("usageHistory", json!({ "chargingCycles": n }))
        }),
        ("usageHistory.dischargingCycles", |n| {
            ("usageHistory", json!({ "dischargingCycles": n }))
        }),
        ("harmfulEvents.deepDischargeEvents", |n| {
            (
                "expectedLifetime",
                json!({ "harmfulEvents": { "deepDischargeEvents": n } }),
            )
        }),
    ];
    for (name, place) in places {
        for (count, accepted) in [(MAX, true), (MAX + 1, false)] {
            let (key, mut member) = place(json!(count));
            if key == "expectedLifetime" {
                member = lifetime(member["harmfulEvents"].clone());
            }
            let value = battery_with(key, member);
            assert_eq!(schema_accepts(&value), accepted, "schema: {name} = {count}");
            assert_eq!(
                serde_json::from_value::<BatteryData>(value).is_ok(),
                accepted,
                "type: {name} = {count}"
            );
        }
    }
    // The newest counts in harmfulEvents are held to the same bound.
    let member = lifetime(json!({ "overchargeEvents": MAX + 1 }));
    assert!(!schema_accepts(&battery_with("expectedLifetime", member)));
}
