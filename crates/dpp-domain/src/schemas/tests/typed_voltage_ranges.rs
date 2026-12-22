//! The schema and the Rust types agree on what a per-voltage temperature range and the
//! statement about the separate-collection symbol hold.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use super::typed_values::{battery_with, schema_accepts};
use crate::product_group::BatteryData;

/// The four keys that hold a range: the shared one and one for each voltage.
const RANGE_KEYS: [&str; 4] = [
    "voltageTemperatureRange",
    "minimalVoltageTemperatureRange",
    "nominalVoltageTemperatureRange",
    "maximumVoltageTemperatureRange",
];

fn judged(key: &str, member: &Value) -> (bool, bool) {
    let battery = battery_with(key, member.clone());
    (
        schema_accepts(&battery),
        serde_json::from_value::<BatteryData>(battery).is_ok(),
    )
}

/// A range is two bounds in degrees Celsius, both stated, and the four keys take exactly the
/// same values: the per-voltage ones are the shared one's shape, so a reader holds one type.
#[test]
fn the_schema_and_the_type_agree_on_what_a_range_holds_at_every_key() {
    for key in RANGE_KEYS {
        for (range, accepted) in [
            (json!(null), true),
            (json!({ "minC": -10.0, "maxC": 40.0 }), true),
            (json!({ "minC": 0, "maxC": 35 }), true),
            // The bounds are not compared with each other, by either.
            (json!({ "minC": 40.0, "maxC": -10.0 }), true),
            (json!({ "minC": -10.0 }), false),
            (json!({ "maxC": 40.0 }), false),
            (json!({ "minC": null, "maxC": 40.0 }), false),
            (json!({ "minC": "0", "maxC": 40.0 }), false),
            (json!(40.0), false),
        ] {
            let (by_schema, by_type) = judged(key, &range);
            assert_eq!((by_schema, by_type), (accepted, accepted), "{key}: {range}");
        }
        // A pair of numbers is read by the type as the two bounds, as a derived reader reads a
        // sequence for a struct, and refused by the schema: the type is the lenient side.
        let (by_schema, by_type) = judged(key, &json!([-10.0, 40.0]));
        assert!(!by_schema && by_type, "{key}");
        // A bound the type does not know is refused by the schema and ignored by the type.
        let (by_schema, by_type) = judged(
            key,
            &json!({ "minC": 0.0, "maxC": 40.0, "referenceTest": "x" }),
        );
        assert!(!by_schema && by_type, "{key}");
    }
}

#[test]
fn the_schema_and_the_type_agree_on_the_symbol_statement() {
    for (statement, accepted) in [
        (json!(null), true),
        (json!(true), true),
        (json!(false), true),
        (json!("true"), false),
        (json!(1), false),
        (json!(0), false),
        (json!("applied"), false),
        (json!({}), false),
    ] {
        let (by_schema, by_type) = judged("separateCollectionSymbolApplied", &statement);
        assert_eq!((by_schema, by_type), (accepted, accepted), "{statement}");
    }
}

/// A document written before these keys reads, and is written back without them: nothing is
/// invented for a voltage or for the symbol.
#[test]
fn a_document_without_the_new_keys_reads_and_is_written_without_them() {
    let before = serde_json::to_value(crate::test_support::sample_battery_data()).expect("writes");
    for key in RANGE_KEYS
        .iter()
        .skip(1)
        .chain(&["separateCollectionSymbolApplied"])
    {
        assert!(before.get(*key).is_none(), "{key}");
    }
    let read: BatteryData = serde_json::from_value(before.clone()).expect("reads");
    assert_eq!(read.minimal_voltage_temperature_range, None);
    assert_eq!(read.nominal_voltage_temperature_range, None);
    assert_eq!(read.maximum_voltage_temperature_range, None);
    assert_eq!(read.separate_collection_symbol_applied, None);
    assert_eq!(serde_json::to_value(read).expect("writes"), before);
}
