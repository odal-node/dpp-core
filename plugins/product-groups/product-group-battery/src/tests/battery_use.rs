//! The state of health and the use of a battery: which values belong to it, and when they are owed.

use serde_json::json;

use crate::test_support::{assess, valid_battery};

fn codes(result: &dpp_plugin_sdk::traits::PluginResult) -> Vec<&str> {
    result.warnings.iter().map(|w| w.code.as_str()).collect()
}

// ── Annex VII state of health ────────────────────────────────────────────

/// Part A's two lists are disjoint, and an EV battery reports the one-item
/// one. Declaring the five-parameter list is the wrong set, not a gap.
#[test]
fn an_ev_battery_declaring_the_stationary_parameter_set_is_flagged() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["stateOfHealth"] = json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 88.0,
        "selfDischargeRatePctPerMonth": 1.5
    });
    let result = assess(&data);
    assert!(
        codes(&result).contains(&"battery.annex_vii.wrong_state_of_health_parameter_set"),
        "got: {:?}",
        codes(&result)
    );

    // A first publish refuses it where the battery owes a passport, also without a value.
    data["stateOfHealth"] = json!({ "parameterSet": "stationaryOrLmt" });
    for (placed, refused) in [("2027-02-18", true), ("2027-02-17", false)] {
        data["placedOnMarketDate"] = json!(placed);
        let result = assess(&data);
        let told = result
            .warnings
            .iter()
            .find(|w| w.code == "battery.annex_vii.wrong_state_of_health_parameter_set")
            .expect("the wrong list");
        let says_so = told.message.contains("Publishing will be refused");
        assert_eq!(says_so, refused, "placed on {placed}: {}", told.message);
    }

    data["stateOfHealth"] = json!({ "parameterSet": "electricVehicle", "socePct": 97.0 });
    let result = assess(&data);
    assert!(
        !codes(&result).contains(&"battery.annex_vii.wrong_state_of_health_parameter_set"),
        "the set Annex VII Part A actually asks of an EV battery: {:?}",
        codes(&result)
    );
}

/// Part A does not reach portable or SLI batteries, so there is no set to
/// be wrong about.
#[test]
fn a_battery_outside_annex_vii_part_a_is_not_flagged() {
    let mut data = valid_battery();
    data["batteryType"] = json!("portable");
    data["stateOfHealth"] = json!({ "parameterSet": "electricVehicle", "socePct": 97.0 });
    let result = assess(&data);
    assert!(
        !codes(&result).contains(&"battery.annex_vii.wrong_state_of_health_parameter_set"),
        "got: {:?}",
        codes(&result)
    );
}

/// A new battery is told what it cannot state yet, and never that the point is met. Once it is
/// used, the same values are content it owes.
#[test]
fn a_new_battery_is_told_what_is_not_yet_available() {
    let finding = |data: &serde_json::Value, code: &str| {
        let warnings = assess(data).warnings;
        let found = warnings.into_iter().find(|w| w.code == code);
        found.map(|w| w.message)
    };
    let awaited = "battery.annex_xiii.not_yet_available";
    let missing = "battery.annex_xiii.mandatory_content_incomplete";
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["batteryStatus"] = json!("original");

    let told = finding(&data, awaited).expect("a new battery has not been measured");
    assert!(told.contains("stateOfHealth.socePct"), "{told}");
    assert!(
        told.contains("one of usageHistory.stateOfChargeHistogram / usageHistory.stateOfCharge"),
        "{told}"
    );
    let owed = finding(&data, missing).expect("a draft owes a lot");
    assert!(!owed.contains("stateOfHealth"), "{owed}");
    assert!(!owed.contains("usageHistory"), "{owed}");

    data["usageHistory"] = json!({ "chargingCycles": 3 });
    assert_eq!(finding(&data, awaited), None);
    let owed = finding(&data, missing).expect("a draft owes a lot");
    assert!(owed.contains("stateOfHealth.socePct"), "{owed}");
    assert!(
        owed.contains("usageHistory.chargeDischargeCycles"),
        "{owed}"
    );
}

/// Without a status the plugin asks for it and names what waits on it.
#[test]
fn a_battery_without_a_status_is_asked_for_it() {
    let mut data = valid_battery();
    data["batteryType"] = json!("lmt");
    data.as_object_mut()
        .expect("an object")
        .remove("batteryStatus");
    let warnings = assess(&data).warnings;
    let asked = warnings
        .iter()
        .find(|w| w.code == "battery.annex_xiii.batteryStatus_missing")
        .expect("the status decides whether the battery can be new");
    assert!(
        asked.message.contains("stateOfHealth.remainingCapacityPct"),
        "{}",
        asked.message
    );
    let naming = warnings
        .iter()
        .filter(|w| w.message.contains("batteryStatus"));
    assert_eq!(naming.count(), 1, "once, and with what waits on it");
}
