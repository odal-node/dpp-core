//! Tests of the `product-group-textile` module: validation.

use super::super::*;
use serde_json::{Value, json};

fn textile() -> Value {
    json!({
        // 🚨 The schema has required this since v1.3.0 and this fixture
        // omitted it, so every textile test ran against a record the
        // schema would refuse.
        "productIdentifier": {"scheme": "gs1", "gtin": "09506000134352"},
        "fibreComposition": [
            { "fibre": "cotton", "pct": 60.0 },
            { "fibre": "polyester", "pct": 40.0 }
        ],
        "countryOfOrigin": "BD",
        "careInstructions": "Machine wash 40C",
        "chemicalComplianceStandard": "OEKO-TEX 100",
        "recycledContentPct": 30.0
    })
}

/// Fibres that add up are plausible data, and no act makes that compliance.
#[test]
fn a_plausible_composition_is_not_a_verdict() {
    let r = TextilePlugin
        .calculate_metrics(&textile(), &PluginContext::default())
        .unwrap();
    assert_eq!(r.compliance_status, PluginComplianceStatus::NotAssessed);
    assert_eq!(r.recycled_content_pct(), Some(30.0));
}

#[test]
fn a_composition_that_cannot_be_true_is_refused() {
    for (composition, field, code) in [
        (
            json!([{ "fibre": "cotton", "pct": 50.0 }]),
            "/fibreComposition",
            "invalid",
        ),
        // Adds up to 100, and neither share is one.
        (
            json!([{ "fibre": "cotton", "pct": 150.0 }, { "fibre": "wool", "pct": -50.0 }]),
            "/fibreComposition",
            "invalid",
        ),
        // An incomplete declaration, not one of pure wool.
        (
            json!([{ "fibre": "cotton" }, { "fibre": "wool", "pct": 100.0 }]),
            "/fibreComposition/0/pct",
            "missing",
        ),
        (
            json!([{ "fibre": "cotton", "pct": 60.0 }, { "fibre": "wool", "pct": "40" }]),
            "/fibreComposition/1/pct",
            "type",
        ),
        (
            json!([{ "pct": 100.0 }]),
            "/fibreComposition/0/fibre",
            "missing",
        ),
        (
            json!([{ "fibre": " ", "pct": 100.0 }]),
            "/fibreComposition/0/fibre",
            "missing",
        ),
        (
            json!([{ "fibre": 7, "pct": 100.0 }]),
            "/fibreComposition/0/fibre",
            "type",
        ),
        (
            json!([{ "fibre": "wool", "pct": 100.0, "countryOfOrigin": 5 }]),
            "/fibreComposition/0/countryOfOrigin",
            "type",
        ),
    ] {
        let mut d = textile();
        d["fibreComposition"] = composition.clone();
        match TextilePlugin.validate_input(&d, &PluginContext::default()) {
            Err(PluginError::ValidationErrors(errors)) => {
                assert_eq!(errors.len(), 1, "{composition}: {errors:?}");
                assert_eq!((&*errors[0].field, &*errors[0].code), (field, code));
            }
            other => panic!("{composition}: {other:?}"),
        }
    }
}

/// The interface says that `validate` returns every failure at once.
#[test]
fn a_mistake_in_the_fibres_is_reported_beside_the_others() {
    let mut d = textile();
    d["countryOfOrigin"] = json!("ZZ");
    d["fibreComposition"][0]["pct"] = json!(10.0);
    match TextilePlugin.validate_input(&d, &PluginContext::default()) {
        Err(PluginError::ValidationErrors(errors)) => {
            let fields: Vec<&str> = errors.iter().map(|e| &*e.field).collect();
            assert_eq!(fields, ["/countryOfOrigin", "/fibreComposition"]);
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// Neither the share nor the sum depends on what a fibre is called.
#[test]
fn an_unnamed_fibre_does_not_hide_a_wrong_share() {
    for fibres in [
        json!([{ "pct": -1 }]),
        json!([{ "fibre": 7, "pct": 10 }, { "fibre": "cotton", "pct": 20 }]),
    ] {
        let mut d = textile();
        d["fibreComposition"] = fibres;
        match TextilePlugin.validate_input(&d, &PluginContext::default()) {
            Err(PluginError::ValidationErrors(errors)) => {
                let fields: Vec<&str> = errors.iter().map(|e| &*e.field).collect();
                assert_eq!(fields, ["/fibreComposition/0/fibre", "/fibreComposition"]);
            }
            other => panic!("expected a refusal, got {other:?}"),
        }
    }
}

#[test]
fn a_textile_without_an_identifier_is_refused() {
    let mut d = textile();
    d.as_object_mut()
        .expect("object")
        .remove("productIdentifier");
    match TextilePlugin.validate_input(&d, &PluginContext::default()) {
        Err(PluginError::ValidationErrors(errors)) => assert!(
            errors.iter().any(|e| e.field == "/productIdentifier"),
            "the refusal must name the field: {errors:?}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn missing_fibre_composition_fails_validation() {
    let mut d = textile();
    d.as_object_mut().unwrap().remove("fibreComposition");
    assert!(
        TextilePlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn negative_carbon_footprint_fails_validation() {
    let mut d = textile();
    d["carbonFootprintKgCo2e"] = json!(-10.0);
    assert!(
        TextilePlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}
