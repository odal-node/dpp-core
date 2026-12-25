//! Tests of the `product-group-steel` module: validation.

use super::super::*;
use serde_json::{Value, json};

fn valid() -> Value {
    json!({
        "productIdentifier": {"scheme": "gs1", "gtin": "12345678901231"},
        "co2ePerTonneSteel": 0.35,
        "recycledScrapContentPct": 90.0,
        "productCategory": "long",
        "productionRoute": "electric-arc",
        "countryOfOrigin": "DE"
    })
}

/// No act sets a limit, so neither a low nor a high intensity decides anything.
#[test]
fn no_carbon_intensity_decides_compliance() {
    for route in ["blast-furnace", "electric-arc", "direct-reduction"] {
        for tonnes in [0.0, 0.35, 2.9] {
            let mut d = valid();
            d["productionRoute"] = json!(route);
            d["co2ePerTonneSteel"] = json!(tonnes);
            let r = SteelPlugin
                .calculate_metrics(&d, &PluginContext::default())
                .unwrap();
            assert_eq!(
                r.compliance_status,
                PluginComplianceStatus::NotAssessed,
                "{route}, {tonnes}"
            );
        }
    }
}

/// The schema counts tonnes of CO₂e and the metric kilograms.
#[test]
fn the_carbon_figure_is_reported_in_kilograms() {
    let r = SteelPlugin
        .calculate_metrics(&valid(), &PluginContext::default())
        .unwrap();
    assert_eq!(r.co2e_score(), Some(350.0));
    assert_eq!(r.recycled_content_pct(), Some(90.0));
}

/// A figure whose kilograms are more than a number can hold is a mistake in the data.
#[test]
fn a_carbon_figure_that_overflows_is_refused_at_its_field() {
    let mut d = valid();
    d["co2ePerTonneSteel"] = json!(1e308);
    let refused = SteelPlugin
        .calculate_metrics(&d, &PluginContext::default())
        .unwrap_err();
    let PluginError::ValidationErrors(errors) = refused else {
        panic!("a refused field, not {refused:?}");
    };
    assert_eq!(errors[0].field, "/co2ePerTonneSteel");
}

#[test]
fn missing_country_fails_validation() {
    let mut d = valid();
    d.as_object_mut().unwrap().remove("countryOfOrigin");
    assert!(
        SteelPlugin
            .validate_input(&d, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn unrecognized_production_route_fails_validation() {
    for route in ["Electric-Arc", "electric_arc", "unknown"] {
        let mut d = valid();
        d["productionRoute"] = json!(route);
        assert!(
            SteelPlugin
                .validate_input(&d, &PluginContext::default())
                .is_err(),
            "route {route:?} should fail validation"
        );
    }
}
