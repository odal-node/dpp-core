//! What the plugin accepts and refuses, and what it says about itself.

use dpp_plugin_sdk::rules::batteries::category::BATTERY_TYPES;
use dpp_plugin_sdk::traits::{DppProductGroupPlugin, PluginContext, PluginError};
use serde_json::json;

use crate::BatteryPlugin;
use crate::test_support::valid_battery;

#[test]
fn the_descriptor_names_the_product_group_and_the_current_schema() {
    let descriptor = BatteryPlugin.descriptor();
    assert_eq!(descriptor.check_product_group("battery"), Ok(()));
    assert_eq!(descriptor.check_schema_version("2.12.0"), Ok(()));
    assert_eq!(descriptor.check_schema_version("3.0.0"), Ok(()));
}

#[test]
fn valid_input_passes_validation() {
    assert!(
        BatteryPlugin
            .validate_input(&valid_battery(), &PluginContext::default())
            .is_ok()
    );
}

#[test]
fn missing_product_identifier_fails_with_field_error() {
    let mut data = valid_battery();
    data.as_object_mut().unwrap().remove("productIdentifier");
    let err = BatteryPlugin
        .validate_input(&data, &PluginContext::default())
        .unwrap_err();
    match err {
        PluginError::ValidationErrors(errs) => {
            assert!(
                errs.iter()
                    .any(|e| e.field == "/productIdentifier" && e.code == "missing")
            );
        }
        other => panic!("expected ValidationErrors, got {other:?}"),
    }
}

#[test]
fn a_battery_without_a_category_is_refused() {
    // The category decides which obligations apply, so a record without one
    // cannot be assessed against anything. It used to pass this tier and
    // reach `calculate_metrics`, where `unwrap_or("")` turned the absence
    // into a category no rule matches.
    let mut data = valid_battery();
    data.as_object_mut().expect("object").remove("batteryType");
    match BatteryPlugin.validate_input(&data, &PluginContext::default()) {
        Err(PluginError::ValidationErrors(errors)) => assert!(
            errors.iter().any(|e| e.field == "/batteryType"),
            "the refusal must name the field: {errors:?}"
        ),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn a_category_outside_art_1_3_is_refused() {
    // Art. 1(3) is a closed enumeration whose tie-break rule only works
    // over a closed set, so an unrecognised category is a reason to reject
    // the record rather than absorb it.
    let mut data = valid_battery();
    data["batteryType"] = json!("hypothetical");
    assert!(
        BatteryPlugin
            .validate_input(&data, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn every_art_1_3_category_is_accepted() {
    // The other direction, so the check cannot be tightened into refusing a
    // lawful category. Driven from the shared vocabulary rather than a list
    // written out here, which is the point of there being one.
    for category in BATTERY_TYPES {
        let mut data = valid_battery();
        data["batteryType"] = json!(category);
        assert!(
            BatteryPlugin
                .validate_input(&data, &PluginContext::default())
                .is_ok(),
            "{category} is an Art. 1(3) category and must be accepted"
        );
    }
}

#[test]
fn malformed_gtin_fails() {
    let mut data = valid_battery();
    data["productIdentifier"]["gtin"] = json!("12-34");
    let err = BatteryPlugin
        .validate_input(&data, &PluginContext::default())
        .unwrap_err();
    assert!(matches!(err, PluginError::ValidationErrors(_)));
}

/// 🚨 A battery identified without GS1 is still a battery.
///
/// Scheme 1 is what hid the old defect: while every record carried a bare
/// `gtin`, requiring one always succeeded. Schemes 2 and 3 carry no GTIN
/// at all, so a plugin that asks for one rejects exactly the passports the
/// identifier work introduced.
#[test]
fn a_battery_identified_without_gs1_is_accepted() {
    for identifier in [
        json!({"scheme": "identificationLink", "url": "https://id.acme.example.com/b/1"}),
        json!({"scheme": "did", "did": "did:web:acme.example.com:b:1"}),
    ] {
        let mut data = valid_battery();
        data["productIdentifier"] = identifier.clone();
        assert!(
            BatteryPlugin
                .validate_input(&data, &PluginContext::default())
                .is_ok(),
            "scheme carrying no GTIN was refused: {identifier}"
        );
    }
}

#[test]
fn non_positive_voltage_fails() {
    let mut data = valid_battery();
    data["nominalVoltageV"] = json!(0.0);
    assert!(
        BatteryPlugin
            .validate_input(&data, &PluginContext::default())
            .is_err()
    );
}

/// Schema v2.8.0 no longer requires `co2ePerUnitKg`, so a record without
/// it is valid, and no CO2e metric is invented for it. A value that is
/// present is still held to being non-negative.
#[test]
fn a_record_without_co2e_is_valid_and_reports_no_co2e() {
    let mut data = valid_battery();
    data.as_object_mut().unwrap().remove("co2ePerUnitKg");
    assert!(
        BatteryPlugin
            .validate_input(&data, &PluginContext::default())
            .is_ok()
    );
    let result = BatteryPlugin
        .calculate_metrics(&data, &PluginContext::default())
        .expect("metrics");
    assert_eq!(result.co2e_score(), None);

    data["co2ePerUnitKg"] = json!(-1.0);
    assert!(
        BatteryPlugin
            .validate_input(&data, &PluginContext::default())
            .is_err()
    );
}

#[test]
fn out_of_range_recycled_pct_fails() {
    let mut data = valid_battery();
    data["recycledContentCobaltPct"] = json!(140.0);
    let err = BatteryPlugin
        .validate_input(&data, &PluginContext::default())
        .unwrap_err();
    assert!(matches!(err, PluginError::ValidationErrors(_)));
}
#[test]
fn metrics_reject_invalid_input() {
    let data = json!({ "batteryChemistry": "LFP" });
    assert!(
        BatteryPlugin
            .calculate_metrics(&data, &PluginContext::default())
            .is_err()
    );
}

/// The chemistry is one text up to v2.12.0 and a list from v3.0.0 on. Neither may be empty, and
/// each entry of the list names one that is not stated before.
#[test]
fn a_chemistry_is_a_text_or_a_list_and_says_something() {
    for (chemistry, valid) in [
        (json!("LFP"), true),
        (json!(["lithiumIonLFP"]), true),
        (json!(""), false),
        (json!([]), false),
        (json!(["lithiumIonLFP", "solid-state"]), true),
        (json!([null]), false),
        (json!([" "]), false),
        (json!(["lithiumIonLFP", "lithiumIonLFP"]), false),
        (json!(1), false),
        (json!(null), false),
    ] {
        let mut data = crate::test_support::valid_battery();
        data["batteryChemistry"] = chemistry.clone();
        let result = BatteryPlugin.validate_input(&data, &PluginContext::default());
        assert_eq!(result.is_ok(), valid, "{chemistry}");
    }
}

/// The version says which of the two forms the chemistry has. A host that does not know the version
/// gives none, and then either form is read, as the test above shows.
#[test]
fn a_chemistry_has_the_form_of_its_schema_version() {
    for (version, chemistry, valid) in [
        ("2.7.0", json!("LFP"), true),
        ("2.12.0", json!("LFP"), true),
        ("2.12.0", json!(["lithiumIonLFP"]), false),
        ("3.0.0", json!(["lithiumIonLFP"]), true),
        ("3.0.0", json!("LFP"), false),
    ] {
        let mut data = valid_battery();
        data["batteryChemistry"] = chemistry.clone();
        let context = PluginContext {
            schema_version: Some(version.into()),
            ..PluginContext::default()
        };
        match BatteryPlugin.validate_input(&data, &context) {
            Ok(()) => assert!(valid, "{version} has no {chemistry}"),
            Err(PluginError::ValidationErrors(errors)) => {
                assert!(!valid, "{version} has {chemistry}: {errors:?}");
                assert_eq!(errors.len(), 1, "{errors:?}");
                assert_eq!(errors[0].field, "/batteryChemistry");
                assert_eq!(errors[0].code, "type");
            }
            Err(other) => panic!("expected ValidationErrors, got {other:?}"),
        }
    }
}

/// A list states a chemistry on the Commission's list by its code. The word of an earlier version
/// and another letter case are refused, and the answer names the code.
#[test]
fn a_listed_chemistry_is_stated_by_its_code() {
    for name in ["LFP", "lithiumionlfp", " lithiumIonLFP"] {
        let mut data = valid_battery();
        data["batteryChemistry"] = json!(["solid-state", name]);
        match BatteryPlugin.validate_input(&data, &PluginContext::default()) {
            Err(PluginError::ValidationErrors(errors)) => {
                assert_eq!(errors.len(), 1, "{errors:?}");
                assert_eq!(errors[0].field, "/batteryChemistry/1");
                assert!(errors[0].message.contains("'lithiumIonLFP'"), "{errors:?}");
            }
            other => panic!("{name}: expected ValidationErrors, got {other:?}"),
        }
    }
}
