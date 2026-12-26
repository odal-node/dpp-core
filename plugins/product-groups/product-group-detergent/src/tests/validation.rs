//! Tests of the `product-group-detergent` module: validation.

use super::super::*;
use serde_json::json;

fn valid() -> Value {
    json!({
        "productIdentifier": {"scheme": "gs1", "gtin": "12345678901231"},
        "productType": "laundry",
        "format": "liquid",
        "surfactants": [
            { "name": "LAS", "biodegradable": true, "concentrationBand": "5-15%" }
        ],
        "countryOfOrigin": "DE",
        "co2ePerUnitKg": 1.2
    })
}

/// The data does not say whether the exemption for disinfectants applies, so this is
/// never a verdict.
#[test]
fn a_surfactant_that_is_not_biodegradable_gets_a_warning_that_names_it() {
    let mut d = valid();
    let good = d["surfactants"][0].clone();
    let mut bad = good.clone();
    bad["biodegradable"] = json!(false);
    for (surfactants, named) in [
        (json!([good]), vec![]),
        (json!([good, bad]), vec!["/surfactants/1/biodegradable"]),
    ] {
        d["surfactants"] = surfactants;
        let r = DetergentPlugin
            .calculate_metrics(&d, &PluginContext::default())
            .unwrap();
        assert_eq!(r.compliance_status, PluginComplianceStatus::NotAssessed);
        assert!(r.violations.is_empty());
        let fields: Vec<_> = r.warnings.iter().map(|w| w.field.as_str()).collect();
        assert_eq!(fields, named);
    }
}

#[test]
fn empty_surfactants_fails_validation() {
    let mut d = valid();
    d["surfactants"] = json!([]);
    assert!(
        DetergentPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn undeclared_biodegradable_fails_validation() {
    // biodegradable omitted must be rejected, not silently NotAssessed.
    let mut d = valid();
    d["surfactants"] = json!([{ "name": "LAS", "concentrationBand": "5-15%" }]);
    assert!(
        DetergentPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

/// The interface says that `validate` returns every failure at once.
#[test]
fn a_mistake_in_a_surfactant_is_reported_beside_the_others() {
    let mut d = valid();
    d["countryOfOrigin"] = json!("ZZ");
    d["surfactants"][0]["biodegradable"] = json!("yes");
    match DetergentPlugin.validate_input(&d, &PluginContext::default()) {
        Err(PluginError::ValidationErrors(errors)) => {
            let fields: Vec<&str> = errors.iter().map(|e| &*e.field).collect();
            assert_eq!(fields, ["/countryOfOrigin", "/surfactants/0/biodegradable"]);
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn an_undeclared_biodegradable_and_one_of_the_wrong_type_have_different_codes() {
    let code = |surfactant: Value| {
        let mut d = valid();
        d["surfactants"] = json!([surfactant]);
        match DetergentPlugin.validate_input(&d, &PluginContext::default()) {
            Err(PluginError::ValidationErrors(errors)) => errors[0].code.clone(),
            other => panic!("expected a validation error, got {other:?}"),
        }
    };
    assert_eq!(code(json!({ "name": "LAS" })), "missing");
    assert_eq!(
        code(json!({ "name": "LAS", "biodegradable": null })),
        "missing"
    );
    assert_eq!(
        code(json!({ "name": "LAS", "biodegradable": "yes" })),
        "type"
    );
}

#[test]
fn negative_co2e_fails_validation() {
    let mut d = valid();
    d["co2ePerUnitKg"] = json!(-999.0);
    assert!(
        DetergentPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}
