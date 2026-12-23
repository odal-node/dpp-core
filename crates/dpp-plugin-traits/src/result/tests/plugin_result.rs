//! Metrics a result may and may not hold.

use super::super::*;

#[test]
fn a_metric_is_read_back_by_its_name() {
    let result = PluginResult::new(PluginComplianceStatus::NotAssessed)
        .with_metric(METRIC_CO2E_SCORE, 85.4)
        .maybe_metric(METRIC_RECYCLED_CONTENT_PCT, Some(12.5))
        .maybe_metric(METRIC_REPAIRABILITY_INDEX, None);
    assert_eq!(result.co2e_score(), Some(85.4));
    assert_eq!(result.recycled_content_pct(), Some(12.5));
    assert_eq!(result.repairability_index(), None);
    let repairable = result.clone().with_metric(METRIC_REPAIRABILITY_INDEX, 7.5);
    assert_eq!(repairable.repairability_index(), Some(7.5));
    assert_eq!(result.non_finite_metric(), None);
}

#[test]
fn a_metric_that_is_not_finite_is_named() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let result = PluginResult::new(PluginComplianceStatus::Compliant)
            .with_metric(METRIC_CO2E_SCORE, 1.0);
        let stated = result.clone().with_metric("water_use_litres", value);
        assert_eq!(stated.non_finite_metric(), Some("water_use_litres"));
        let maybe = result.maybe_metric("water_use_litres", Some(value));
        assert_eq!(maybe.non_finite_metric(), Some("water_use_litres"));
    }
}

#[test]
fn a_product_is_non_compliant_when_a_violation_is_named_and_only_then() {
    use PluginComplianceStatus::*;
    for status in [
        Compliant,
        NonCompliant,
        NotAssessed,
        PassthroughNoValidation,
        NotImplemented,
    ] {
        let finding = || PluginFinding::new("sample.v", "/a", "found");
        let silent = PluginResult::new(status).with_warning(finding());
        let named = silent.clone().with_violation(finding());
        assert_eq!(silent.status_matches_violations(), status != NonCompliant);
        assert_eq!(named.status_matches_violations(), status == NonCompliant);
    }
}
