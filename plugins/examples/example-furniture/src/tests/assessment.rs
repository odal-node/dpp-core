//! What the plugin refuses, and what its own rule makes of the rest.

use super::super::*;
use serde_json::{Value, json};

/// The chair beside `README.md`.
fn chair() -> Value {
    serde_json::from_str(include_str!("../../chair.json")).expect("the chair is JSON")
}

/// The codes of the warnings for the chair with this recycled content.
fn warnings(recycled: Value) -> Vec<String> {
    let mut data = chair();
    data["recycledContentPct"] = recycled;
    let result = ExampleFurniture
        .calculate_metrics(&data, &PluginContext::default())
        .expect("the chair is right");
    // Our own rule never turns into a verdict on a law.
    assert_eq!(
        result.compliance_status,
        PluginComplianceStatus::NotAssessed
    );
    assert!(result.violations.is_empty());
    result.warnings.into_iter().map(|w| w.code).collect()
}

#[test]
fn the_own_rule_warns_below_the_minimum_and_not_at_it() {
    assert_eq!(warnings(json!(29.9)), ["example.recycled_content.low"]);
    assert!(warnings(json!(30)).is_empty());
}

#[test]
fn a_figure_that_is_not_stated_is_not_taken_for_zero() {
    assert_eq!(warnings(Value::Null), ["example.recycled_content.missing"]);
}

#[test]
fn every_wrong_field_is_named_at_once() {
    let mut data = chair();
    data["productType"] = json!("throne");
    data["countryOfOrigin"] = json!("Germany");
    let refused = ExampleFurniture.calculate_metrics(&data, &PluginContext::default());
    let Err(PluginError::ValidationErrors(errors)) = refused else {
        panic!("expected the fields that are wrong, got {refused:?}");
    };
    let fields: Vec<_> = errors.iter().map(|e| e.field.as_str()).collect();
    assert_eq!(fields, ["/productType", "/countryOfOrigin"]);
}
