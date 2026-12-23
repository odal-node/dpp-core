//! Tests of the `product-group-toy` module: validation.

use super::super::*;
use serde_json::json;

fn valid() -> Value {
    json!({
        "productIdentifier": {"scheme": "gs1", "gtin": "12345678901231"},
        "ageGroup": "3-6",
        "primaryMaterial": "wood",
        "ceMarking": true,
        "countryOfOrigin": "DE"
    })
}

#[test]
fn ce_marked_toy_is_not_assessed() {
    assert_eq!(
        ToyPlugin
            .calculate_metrics(&valid(), &PluginContext::default())
            .unwrap()
            .compliance_status,
        PluginComplianceStatus::NotAssessed
    );
}

/// The Regulation applies from 1 August 2030. Before that, or on a day nobody knows, it
/// governs no toy.
#[test]
fn a_missing_ce_marking_breaks_the_law_from_the_day_it_applies() {
    let assess = |placed: Option<&str>| {
        let mut d = valid();
        d["ceMarking"] = json!(false);
        let context = PluginContext {
            law_in_force_on: placed.map(str::to_owned),
            ..PluginContext::default()
        };
        ToyPlugin.calculate_metrics(&d, &context).unwrap()
    };
    for placed in ["2030-08-01", "2031-01-01"] {
        let r = assess(Some(placed));
        assert_eq!(r.compliance_status, PluginComplianceStatus::NonCompliant);
        assert_eq!(r.violations[0].code, "toy.ce_marking.missing", "{placed}");
        assert!(r.warnings.is_empty());
    }
    for placed in [None, Some("2030-07-31")] {
        let r = assess(placed);
        assert_eq!(r.compliance_status, PluginComplianceStatus::NotAssessed);
        assert_eq!(r.warnings[0].code, "toy.ce_marking.missing", "{placed:?}");
        assert!(r.violations.is_empty());
    }
}

#[test]
fn ce_marking_must_be_bool() {
    let mut d = valid();
    d["ceMarking"] = json!("yes");
    assert!(
        ToyPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}
