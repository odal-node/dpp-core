//! Defects planted on purpose, to show that each direction of the comparison fails and
//! reports its path. Synthetic schemas exercise the recursion; the battery schema, which
//! the real test uses, exercises the real one.

use serde_json::{Value, json};

use super::comparison::{
    Direction, Mismatch, assert_alternatives_covered, compare, current_schema, empty_arrays,
    mismatches, payload_of,
};
use super::samples::battery;

fn nested_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "cathodeMaterial": { "type": "array", "items": { "$ref": "#/definitions/material" } }
        },
        "additionalProperties": false,
        "definitions": {
            "material": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "weightPct": { "type": "number" }
                },
                "additionalProperties": false
            }
        }
    })
}

fn union_schema() -> Value {
    json!({
        "type": "object",
        "oneOf": [
            {
                "required": ["scheme", "url"],
                "properties": { "scheme": { "const": "link" }, "url": { "type": "string" } },
                "additionalProperties": false
            },
            {
                "required": ["scheme", "did"],
                "properties": { "scheme": { "const": "did" }, "did": { "type": "string" } },
                "additionalProperties": false
            }
        ]
    })
}

/// The comparison alone, on a schema and a payload, sorted by path.
fn compared(schema: &Value, payload: &Value) -> Vec<Mismatch> {
    let mut out = Vec::new();
    compare(schema, schema, payload, "$", &mut out);
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[test]
fn a_schema_property_the_type_omits_is_reported_at_its_nested_path() {
    let found = compared(
        &nested_schema(),
        &json!({ "cathodeMaterial": [ { "name": "graphite" } ] }),
    );
    assert_eq!(
        found,
        vec![Mismatch::new(
            Direction::DeclaredButNotEmitted,
            "$.cathodeMaterial[0].weightPct",
            ""
        )]
    );
}

#[test]
fn a_key_the_type_emits_that_the_schema_does_not_declare_is_reported_at_its_nested_path() {
    let found = compared(
        &nested_schema(),
        &json!({
            "cathodeMaterial": [
                { "name": "graphite", "weightPct": 20.0, "casNumber": "7782-42-5" }
            ]
        }),
    );
    assert_eq!(
        found,
        vec![Mismatch::new(
            Direction::EmittedButUndeclared,
            "$.cathodeMaterial[0].casNumber",
            ""
        )]
    );
}

#[test]
fn both_directions_are_reported_at_the_top_level() {
    let schema = json!({
        "type": "object",
        "properties": { "a": { "type": "string" } },
        "additionalProperties": false
    });
    let found = compared(&schema, &json!({ "b": 1 }));
    assert_eq!(
        found,
        vec![
            Mismatch::new(Direction::DeclaredButNotEmitted, "$.a", ""),
            Mismatch::new(Direction::EmittedButUndeclared, "$.b", ""),
        ]
    );
}

#[test]
fn a_sample_that_matches_its_schema_reports_nothing() {
    let found = compared(
        &nested_schema(),
        &json!({ "cathodeMaterial": [ { "name": "graphite", "weightPct": 20.0 } ] }),
    );
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_alternative_the_value_selects_is_compared_and_one_it_does_not_select_is_not() {
    // `scheme: "did"` selects the second alternative, so its missing `did` is reported.
    // The first alternative is not selected, so its `url` is not compared.
    let found = compared(&union_schema(), &json!({ "scheme": "did" }));
    assert_eq!(
        found,
        vec![Mismatch::new(Direction::DeclaredButNotEmitted, "$.did", "")]
    );
}

#[test]
fn a_value_no_alternative_selects_is_reported() {
    let found = compared(&union_schema(), &json!({ "scheme": "other" }));
    let positions: Vec<(Direction, &str)> = found
        .iter()
        .map(|m| (m.direction, m.path.as_str()))
        .collect();
    assert_eq!(
        positions,
        vec![
            (Direction::NoAlternative, "$"),
            (Direction::EmittedButUndeclared, "$.scheme"),
        ]
    );
}

#[test]
fn a_keyword_that_declares_properties_and_is_not_modelled_is_reported() {
    let schema = json!({
        "type": "object",
        "allOf": [ { "properties": { "a": { "type": "string" } } } ]
    });
    let found = compared(&schema, &json!({}));
    assert_eq!(
        found,
        vec![Mismatch::new(Direction::Unmodelled, "$", "allOf")]
    );
}

#[test]
fn a_keyword_that_is_not_modelled_inside_a_selected_alternative_is_reported() {
    let mut schema = union_schema();
    schema["oneOf"][1]["allOf"] = json!([ { "properties": { "issuer": { "type": "string" } } } ]);
    schema["oneOf"][1]["additionalProperties"] = json!({ "type": "string" });
    let found = compared(
        &schema,
        &json!({ "scheme": "did", "did": "did:web:example.com" }),
    );
    assert_eq!(
        found,
        vec![
            Mismatch::new(Direction::Unmodelled, "$", "allOf"),
            Mismatch::new(
                Direction::Unmodelled,
                "$",
                "additionalProperties (schema form)"
            ),
        ]
    );
}

#[test]
#[should_panic(expected = "selects one of its anyOf alternatives")]
fn an_any_of_alternative_beside_a_one_of_that_no_value_selects_fails() {
    // `stateOfHealth` keeps its `oneOf`, and gains an `anyOf` whose second alternative
    // neither listed value selects: each carries a key whose `const` it contradicts.
    let mut schema = current_schema("battery");
    let node = &mut schema["properties"]["stateOfHealth"];
    let mut any_of = node["oneOf"].clone();
    any_of.as_array_mut().expect("an array").push(json!({
        "properties": {
            "socePct": { "const": -1 },
            "remainingCapacityPct": { "const": -1 }
        }
    }));
    node["anyOf"] = any_of;
    assert_alternatives_covered(&schema, "battery");
}

#[test]
fn an_empty_array_in_a_sample_is_found() {
    let mut empty = Vec::new();
    empty_arrays(&json!({ "a": [], "b": [ { "c": [] } ] }), "$", &mut empty);
    assert_eq!(empty, vec!["$.a".to_owned(), "$.b[0].c".to_owned()]);
}

#[test]
fn the_battery_schema_reports_a_property_the_type_drops_at_its_path() {
    let mut payload = payload_of(&battery());
    payload
        .as_object_mut()
        .expect("object")
        .remove("nominalVoltageV");
    let found = mismatches(&current_schema("battery"), "battery", &payload);
    assert_eq!(
        found,
        vec![Mismatch::new(
            Direction::DeclaredButNotEmitted,
            "$.nominalVoltageV",
            ""
        )]
    );
}

#[test]
fn the_battery_schema_reports_a_nested_property_the_type_drops_at_its_path() {
    let mut payload = payload_of(&battery());
    payload["cathodeMaterial"][0]
        .as_object_mut()
        .expect("object")
        .remove("weightPct");
    payload["stateOfHealth"]
        .as_object_mut()
        .expect("object")
        .remove("socePct");
    let found = mismatches(&current_schema("battery"), "battery", &payload);
    assert_eq!(
        found,
        vec![
            Mismatch::new(
                Direction::DeclaredButNotEmitted,
                "$.cathodeMaterial[0].weightPct",
                ""
            ),
            Mismatch::new(
                Direction::DeclaredButNotEmitted,
                "$.stateOfHealth.socePct",
                ""
            ),
        ]
    );
}

#[test]
fn the_battery_schema_reports_an_undeclared_nested_key_at_its_path() {
    let mut payload = payload_of(&battery());
    payload["dynamicPerformance"]
        .as_object_mut()
        .expect("object")
        .insert("bogusField".to_owned(), json!(1));
    let found = mismatches(&current_schema("battery"), "battery", &payload);
    assert_eq!(
        found,
        vec![Mismatch::new(
            Direction::EmittedButUndeclared,
            "$.dynamicPerformance.bogusField",
            ""
        )]
    );
}

#[test]
fn an_alternative_no_sample_selects_is_compared_through_its_listed_value() {
    // The battery sample selects the electric-vehicle alternative of `stateOfHealth`.
    // The stationary alternative is reached only through its listed value, so an
    // undeclared key in that alternative must still be reported.
    let mut schema = current_schema("battery");
    schema["properties"]["stateOfHealth"]["oneOf"][1]["properties"]
        .as_object_mut()
        .expect("object")
        .remove("selfDischargeRatePctPerMonth");
    let found = mismatches(&schema, "battery", &payload_of(&battery()));
    assert_eq!(
        found,
        vec![Mismatch::new(
            Direction::EmittedButUndeclared,
            "$.stateOfHealth.selfDischargeRatePctPerMonth",
            ""
        )]
    );
}
