//! The texts the model keys by language: emitted as the map the passport holds, and left out,
//! with the reason, where the passport holds none or holds only plain text.

use serde_json::{Value, json};

use super::common::{passport_with, with_fields};
use super::omission::{is_emitted, omitted, project};
use crate::semantic::{AccessLevel, BatteryProjection};

/// The five single elements the model keys by language, with the level each sits at.
const SINGLE: [(AccessLevel, &str); 5] = [
    (AccessLevel::Pub, "extinguishingAgent"),
    (AccessLevel::Pub, "notInUseTemperatureRange"),
    (AccessLevel::Pub, "cycleLifeReferenceTest"),
    (AccessLevel::Res1, "detailedComposition"),
    (AccessLevel::Res3, "negativeEvents"),
];

const ITEMS: [&str; 10] = [
    "endUserRoleInWastePrevention",
    "endUserRoleInSeparateCollection",
    "separateCollectionPoints",
    "takeBackCollectionPoints",
    "preparationForReuseFacilities",
    "preparationForRepurposingFacilities",
    "wasteBatteryTreatmentFacilities",
    "wasteBatterySafetyInstructions",
    "batteryLabelSymbolMeaning",
    "batterySubstancesImpact",
];

const BLOCK: &str = "wasteBatteryPreventionManagementInfo";

fn element<'a>(projection: &'a BatteryProjection, level: AccessLevel, key: &str) -> &'a Value {
    projection.documents[&level]
        .get(key)
        .unwrap_or_else(|| panic!("`{key}` is missing from the {} document", level.key()))
}

/// The ten items, each stated in `en-IE`.
fn waste_items() -> Value {
    let items: serde_json::Map<String, Value> = ITEMS
        .iter()
        .map(|item| {
            (
                (*item).to_owned(),
                json!({ "en-IE": format!("Text of {item}") }),
            )
        })
        .collect();
    Value::Object(items)
}

#[test]
fn a_text_stated_by_language_is_emitted_as_its_language_map() {
    for category in ["ev", "industrial", "lmt"] {
        let projection = project(&passport_with(super::common::battery(category)));
        assert_eq!(
            element(&projection, AccessLevel::Pub, "extinguishingAgent"),
            &json!({ "en-IE": "Dry powder for small fires" })
        );
        assert_eq!(
            element(&projection, AccessLevel::Pub, "cycleLifeReferenceTest"),
            &json!({ "en-IE": "IEC 62660-1, 1 C charge at 25 C" })
        );
        assert_eq!(
            element(&projection, AccessLevel::Res1, "detailedComposition"),
            &json!({ "en-IE": "LiFePO4 cathode, graphite anode, LiPF6 electrolyte" })
        );
        assert_eq!(
            element(&projection, AccessLevel::Res3, "negativeEvents"),
            &json!({ "en-IE": "None recorded" })
        );
        // The range and its test are one element, stated together.
        let range = element(&projection, AccessLevel::Pub, "notInUseTemperatureRange");
        assert_eq!(
            range["notInUseTemperatureRangeTest"],
            json!({ "en-IE": "IEC 62660-1, storage" })
        );
        assert_eq!(range["valueRange"]["lowerBound"], json!(-20.0));
        assert_eq!(range["valueRange"]["upperBound"], json!(45.0));
        assert_eq!(range.as_object().map(serde_json::Map::len), Some(2));
        for (level, name) in SINGLE {
            assert!(
                !projection
                    .omitted
                    .iter()
                    .any(|o| o.level == level && o.element == name),
                "{name}"
            );
        }
    }
}

#[test]
fn every_language_a_text_states_is_emitted_in_the_order_of_the_tags() {
    let data = with_fields(
        "ev",
        json!({ "extinguishingAgent": {
            "sv-SE": "Torrt pulver",
            "en-IE": "Dry powder",
            "de-AT": "Trockenpulver"
        } }),
    );
    let projection = project(&passport_with(data));
    let agent = element(&projection, AccessLevel::Pub, "extinguishingAgent");
    assert_eq!(
        serde_json::to_string(agent).expect("serialises"),
        r#"{"de-AT":"Trockenpulver","en-IE":"Dry powder","sv-SE":"Torrt pulver"}"#
    );
}

/// A passport that holds the plain text of the earlier schema versions and no text by language
/// is left out with the reason that the text has no language, and none is invented for it.
#[test]
fn a_plain_text_with_no_language_is_left_out_and_never_given_one() {
    let data = with_fields(
        "ev",
        json!({
            "extinguishingAgent": null,
            "cycleLifeReferenceTest": null,
            "notInUseTemperatureRangeTest": null,
            "detailedComposition": null,
            "usageHistory": { "negativeEvents": ["collision; pack deformed"] }
        }),
    );
    let projection = project(&passport_with(data));
    // Each of these has a plain-text key of an earlier version in the fixture. The detailed
    // composition has none.
    for (level, name) in [
        (AccessLevel::Pub, "extinguishingAgent"),
        (AccessLevel::Pub, "notInUseTemperatureRange"),
        (AccessLevel::Pub, "cycleLifeReferenceTest"),
        (AccessLevel::Res3, "negativeEvents"),
    ] {
        let reason = omitted(&projection, level, name).reason;
        assert!(reason.contains("no language"), "{name}: {reason}");
        assert!(reason.contains("none is invented"), "{name}: {reason}");
        assert!(!is_emitted(&projection, level, name), "{name}");
    }
    let reason = omitted(&projection, AccessLevel::Res1, "detailedComposition").reason;
    assert_eq!(reason, "the detailed composition is not recorded");
}

#[test]
fn a_text_the_passport_does_not_state_at_all_is_left_out_with_its_own_reason() {
    let data = with_fields(
        "industrial",
        json!({
            "extinguishingAgent": null,
            "usableExtinguishingAgent": null,
            "cycleLifeReferenceTest": null,
            "expectedLifetimeReferenceTest": null,
            "notInUseTemperatureRangeTest": null,
            "notInUseTemperatureReferenceTest": null,
            "detailedComposition": null,
            "usageHistory": { "chargeDischargeCycles": 7 }
        }),
    );
    let projection = project(&passport_with(data));
    for (level, name, reason) in [
        (
            AccessLevel::Pub,
            "extinguishingAgent",
            "the extinguishing agent is not recorded",
        ),
        (
            AccessLevel::Pub,
            "cycleLifeReferenceTest",
            "the reference test of the cycle lifetime is not recorded",
        ),
        (
            AccessLevel::Pub,
            "notInUseTemperatureRange",
            "the test the not-in-use temperature range was measured under is not recorded, and the model requires it with the range",
        ),
        (
            AccessLevel::Res1,
            "detailedComposition",
            "the detailed composition is not recorded",
        ),
        (
            AccessLevel::Res3,
            "negativeEvents",
            "no negative events are recorded",
        ),
    ] {
        assert_eq!(omitted(&projection, level, name).reason, reason, "{name}");
        assert!(!is_emitted(&projection, level, name), "{name}");
    }
}

/// The model states the not-in-use range and its test together and requires both.
#[test]
fn the_not_in_use_range_is_stated_with_its_test_or_not_at_all() {
    let no_range = with_fields("ev", json!({ "notInUseTemperatureRange": null }));
    let projection = project(&passport_with(no_range));
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, "notInUseTemperatureRange").reason,
        "the not-in-use temperature range is not recorded"
    );
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "notInUseTemperatureRange"
    ));
}

#[test]
fn the_waste_information_is_emitted_when_all_ten_items_are_stated() {
    let data = with_fields("ev", json!({ "wasteBatteryManagement": waste_items() }));
    let projection = project(&passport_with(data));
    let block = element(&projection, AccessLevel::Pub, BLOCK);
    assert_eq!(block, &waste_items());
    for item in ITEMS {
        assert_eq!(block[item], json!({ "en-IE": format!("Text of {item}") }));
    }
    assert!(
        !projection
            .omitted
            .iter()
            .any(|o| o.element.starts_with(BLOCK))
    );
}

/// The model's block holds all ten items. Fewer is left out whole, naming each item that is not
/// recorded and none that is.
#[test]
fn the_waste_information_is_left_out_whole_when_an_item_is_not_stated() {
    let mut items = waste_items();
    items
        .as_object_mut()
        .expect("an object")
        .remove("separateCollectionPoints");
    items["batterySubstancesImpact"] = Value::Null;
    let data = with_fields("ev", json!({ "wasteBatteryManagement": items }));
    let projection = project(&passport_with(data));
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, BLOCK).reason,
        "the model's element holds all ten items together, and not every one is recorded, so none is stated"
    );
    assert!(!is_emitted(&projection, AccessLevel::Pub, BLOCK));
    let listed: Vec<&str> = projection
        .omitted
        .iter()
        .filter(|o| {
            o.element
                .starts_with("wasteBatteryPreventionManagementInfo.")
        })
        .map(|o| o.element)
        .collect();
    assert_eq!(
        listed,
        [
            "wasteBatteryPreventionManagementInfo.separateCollectionPoints",
            "wasteBatteryPreventionManagementInfo.batterySubstancesImpact"
        ]
    );
}

/// The one legacy text names no item and records no language, so it states none of the ten.
#[test]
fn the_single_legacy_waste_text_is_never_read_as_an_item() {
    let projection = project(&passport_with(super::common::battery("ev")));
    let reason = omitted(&projection, AccessLevel::Pub, BLOCK).reason;
    assert!(reason.contains("no language"), "{reason}");
    assert!(
        reason.contains("not read as any of the ten items"),
        "{reason}"
    );
    assert!(!is_emitted(&projection, AccessLevel::Pub, BLOCK));
    for item in ITEMS {
        assert!(
            projection
                .omitted
                .iter()
                .any(|o| o.element == format!("{BLOCK}.{item}")),
            "{item}"
        );
    }

    let none = with_fields("ev", json!({ "wasteBatteryInformation": null }));
    let projection = project(&passport_with(none));
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, BLOCK).reason,
        "the waste-battery information is not recorded"
    );
}
