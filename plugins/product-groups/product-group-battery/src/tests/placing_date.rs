//! The day the battery was placed on the market, from the host or from the data.

use dpp_plugin_sdk::traits::{DppProductGroupPlugin, PluginContext, PluginError, PluginResult};
use serde_json::{Value, json};

use crate::BatteryPlugin;
use crate::test_support::valid_battery;

fn given(date: &str) -> PluginContext {
    PluginContext {
        law_in_force_on: Some(date.to_owned()),
        ..PluginContext::default()
    }
}

/// An EV battery that declares too little cobalt for 2031 and states no date.
fn undated_battery() -> Value {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["batteryChemistry"] = json!("NMC");
    data["recycledContentCobaltPct"] = json!(12.0);
    data["recycledContentReportingYear"] = json!(2032);
    data.as_object_mut()
        .expect("a battery is an object")
        .remove("placedOnMarketDate");
    data
}

fn assess(data: &Value, context: &PluginContext) -> PluginResult {
    BatteryPlugin
        .calculate_metrics(data, context)
        .expect("a valid battery")
}

fn has(result: &PluginResult, code: &str) -> bool {
    result.warnings.iter().any(|w| w.code == code)
}

/// 🚨 A passport that states the date was assessed as if nobody had. The battery's
/// Art. 8 shares were not checked, and the finding said the date was missing.
#[test]
fn a_date_on_the_passport_alone_is_enough() {
    let result = assess(&undated_battery(), &given("2032-01-01"));
    assert!(!has(
        &result,
        "battery.recycled_content.market_date_missing"
    ));
    assert!(!has(
        &result,
        "battery.annex_xiii.placedOnMarketDate_missing"
    ));
    let shortfall = result
        .violations
        .iter()
        .find(|w| w.code == "battery.recycled_content.cobalt_below_2031_target")
        .expect("12 % cobalt is below the 2031 minimum");
    assert!(shortfall.message.contains("(binding for this battery)"));
}

#[test]
fn where_the_date_is_stated_does_not_change_the_answer() {
    let mut dated = undated_battery();
    dated["placedOnMarketDate"] = json!("2032-01-01");
    let unknown = PluginContext::default();
    let from_the_host = assess(&undated_battery(), &given("2032-01-01"));
    assert_eq!(assess(&dated, &unknown), from_the_host);
    assert_eq!(assess(&dated, &given("2032-01-01")), from_the_host);
}

#[test]
fn a_date_nobody_gives_is_reported_and_not_guessed() {
    let result = assess(&undated_battery(), &PluginContext::default());
    assert!(has(&result, "battery.recycled_content.market_date_missing"));
    assert!(has(
        &result,
        "battery.annex_xiii.placedOnMarketDate_missing"
    ));
}

#[test]
fn two_dates_that_differ_are_refused() {
    let mut dated = undated_battery();
    dated["placedOnMarketDate"] = json!("2030-06-01");
    let Err(PluginError::ValidationErrors(errors)) =
        BatteryPlugin.validate_input(&dated, &given("2032-01-01"))
    else {
        panic!("a battery with two placing dates was accepted");
    };
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].field, "/placedOnMarketDate");
    assert_eq!(errors[0].code, "conflict");
    assert!(errors[0].message.contains("2030-06-01"));
    assert!(errors[0].message.contains("2032-01-01"));
}
