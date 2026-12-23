//! Tests of the `product-group-electronics` module: validation.

use super::super::*;
use serde_json::{Value, json};

fn base() -> Value {
    json!({
        "productIdentifier": {"scheme": "gs1", "gtin": "12345678901231"},
        "productCategory": "smartphone",
        "energyEfficiencyClass": "A",
        "co2ePerUnitKg": 55.0
    })
}

fn assess(d: &Value) -> PluginResult {
    ElectronicsPlugin
        .calculate_metrics(d, &PluginContext::default())
        .expect("valid data")
}

/// The score is an object in every schema version this plugin declares.
#[test]
fn a_repairability_score_is_read_from_its_object() {
    let mut d = base();
    d["repairabilityScore"] = json!({ "overall": 7.5, "criteria": [] });
    assert_eq!(assess(&d).repairability_index(), Some(7.5));
    assert_eq!(assess(&base()).repairability_index(), None);
}

/// A class on a label and a heuristic settle nothing: neither Regulation sets a
/// lowest class or a lowest score.
#[test]
fn no_energy_class_and_no_score_decides_compliance() {
    for class in ["A", "B", "C", "D", "E", "F", "G"] {
        for score in [0.0, 3.9, 10.0] {
            let mut d = base();
            d["energyEfficiencyClass"] = json!(class);
            d["repairabilityScore"] = json!({ "overall": score });
            let result = assess(&d);
            assert_eq!(
                result.compliance_status,
                PluginComplianceStatus::NotAssessed,
                "class {class}, score {score}"
            );
            assert!(result.violations.is_empty() && result.warnings.is_empty());
        }
    }
}

#[test]
fn invalid_energy_class_fails_validation() {
    let mut d = base();
    d["energyEfficiencyClass"] = json!("Z");
    assert!(
        ElectronicsPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn out_of_scope_product_category_fails_validation() {
    // "laptop" is not within Regulation (EU) 2023/1670 Art. 1(1)'s scope.
    let mut d = base();
    d["productCategory"] = json!("laptop");
    assert!(
        ElectronicsPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn a_repairability_score_that_is_none_fails_validation() {
    for score in [
        json!(7.5),
        json!({}),
        json!({ "overall": 10.1 }),
        json!({ "overall": "high" }),
    ] {
        let mut d = base();
        d["repairabilityScore"] = score.clone();
        assert!(
            ElectronicsPlugin
                .validate_input(&d, &PluginContext::default())
                .is_err(),
            "{score}"
        );
    }
}
