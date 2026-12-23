//! The content of a passport is asked of a battery that owes one.

use dpp_plugin_sdk::traits::{DppProductGroupPlugin, PluginContext};
use serde_json::json;

use crate::BatteryPlugin;
use crate::test_support::valid_battery;

/// A battery that owes no passport is published without this content, so the finding would
/// promise a refusal that never comes, in a document that is signed.
#[test]
fn a_battery_that_owes_no_passport_is_not_told_its_publishing_will_be_refused() {
    let content = |data: &serde_json::Value, placed: Option<&str>| -> Vec<String> {
        let context = PluginContext {
            law_in_force_on: placed.map(str::to_owned),
            ..PluginContext::default()
        };
        BatteryPlugin
            .calculate_metrics(data, &context)
            .expect("a valid battery")
            .warnings
            .into_iter()
            .map(|w| w.code)
            .filter(|code| code.starts_with("battery.annex_xiii."))
            .collect()
    };
    let (before, first) = (Some("2027-02-17"), Some("2027-02-18"));
    for (battery_type, capacity, placed, owes) in [
        ("industrial", 2.0, None, false),
        ("industrial", 2.0, first, false),
        ("industrial", 2.1, before, false),
        ("industrial", 2.1, first, true),
        ("industrial", 2.1, None, true),
        ("ev", 60.0, before, false),
        ("ev", 60.0, first, true),
        ("ev", 60.0, None, true),
        ("lmt", 0.5, before, false),
        ("lmt", 0.5, first, true),
    ] {
        let mut data = valid_battery();
        data["batteryType"] = json!(battery_type);
        data["ratedCapacityKwh"] = json!(capacity);
        // A value the guidance bars, which such a battery may state as well.
        data["carbonFootprintClass"] = json!("B");
        let codes = content(&data, placed);
        assert_eq!(
            !codes.is_empty(),
            owes,
            "{battery_type} of {capacity} kWh placed {placed:?}: {codes:?}"
        );
    }
    // No capacity is stated: from the first day that leaves the obligation open.
    let data = valid_battery();
    assert!(data.get("ratedCapacityKwh").is_none());
    assert!(!content(&data, first).is_empty());
    assert!(content(&data, before).is_empty());
}
