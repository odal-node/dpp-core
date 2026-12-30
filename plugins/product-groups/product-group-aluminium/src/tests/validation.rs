//! Tests of the `product-group-aluminium` module: validation.

use super::super::*;
use serde_json::{Value, json};

fn valid() -> Value {
    json!({
        "productIdentifier": {"scheme": "gs1", "gtin": "12345678901231"},
        "alloyGrade": "6xxx",
        "productionRoute": "secondary-recycled",
        "co2ePerTonneKg": 600.0,
        "recycledContentPct": 75.0,
        "countryOfOrigin": "NO"
    })
}

/// No act sets a limit, so neither a low nor a high intensity decides anything.
#[test]
fn no_carbon_intensity_decides_compliance() {
    for route in ["primary", "secondary-recycled", "mixed"] {
        for kg in [0.0, 600.0, 15_000.0] {
            let mut d = valid();
            d["productionRoute"] = json!(route);
            d["co2ePerTonneKg"] = json!(kg);
            let r = AluminiumPlugin
                .calculate_metrics(&d, &PluginContext::default())
                .unwrap();
            assert_eq!(
                r.compliance_status,
                PluginComplianceStatus::NotAssessed,
                "{route}, {kg}"
            );
            assert_eq!(r.co2e_score(), Some(kg));
        }
    }
}

#[test]
fn out_of_range_recycled_pct_fails() {
    let mut d = valid();
    d["recycledContentPct"] = json!(120.0);
    assert!(
        AluminiumPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn unrecognized_production_route_fails_validation() {
    for route in ["Primary", "electric_arc", "unknown"] {
        let mut d = valid();
        d["productionRoute"] = json!(route);
        assert!(
            AluminiumPlugin
                .validate_input(&d, &PluginContext::default())
                .is_err(),
            "route {route:?} should fail validation"
        );
    }
}
