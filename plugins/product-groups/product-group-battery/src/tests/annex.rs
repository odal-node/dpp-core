//! Annex XIII content per battery category, and the Annex VII state-of-health
//! parameter set.

use dpp_plugin_sdk::traits::{DppProductGroupPlugin, PluginContext, PluginResult};
use serde_json::json;

use crate::BatteryPlugin;
use crate::test_support::{assess, valid_battery};

// ── Annex XIII per-category content ──────────────────────────────────────

fn codes(result: &PluginResult) -> Vec<&str> {
    result.warnings.iter().map(|w| w.code.as_str()).collect()
}

/// A category the guidance covers gets told what it still owes — once.
#[test]
fn a_covered_category_is_warned_about_missing_mandatory_content() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    let result = assess(&data);

    let hits = codes(&result)
        .into_iter()
        .filter(|c| *c == "battery.annex_xiii.mandatory_content_incomplete")
        .count();
    assert_eq!(
        hits,
        1,
        "one summary finding, not one per field: {:?}",
        codes(&result)
    );

    let msg = &result
        .warnings
        .iter()
        .find(|w| w.code == "battery.annex_xiii.mandatory_content_incomplete")
        .unwrap()
        .message;
    assert!(
        msg.contains("batteryModelId") && msg.contains("manufacturingDate"),
        "the finding must name what is missing: {msg}"
    );
    // The Art. 77(3) identifier is the passport's carrier identifier, not a
    // payload field, so the superseded one is not owed.
    assert!(
        !msg.contains("batteryPassportNumber"),
        "a superseded field is not mandatory content: {msg}"
    );
}

/// Art. 38(6) identifies a battery by a model identification, or a product number, or
/// another element. Any one meets the point; none is reported once, as the group.
#[test]
fn any_one_identification_field_meets_the_point() {
    const INCOMPLETE: &str = "battery.annex_xiii.mandatory_content_incomplete";
    for field in [
        "batteryModelId",
        "batteryProductNumber",
        "batteryOtherIdentificationElement",
    ] {
        let mut data = valid_battery();
        data["batteryType"] = json!("ev");
        let none = assess(&data);
        let msg = message(&none, INCOMPLETE).unwrap();
        assert!(
            msg.contains(
                "one of batteryModelId / batteryProductNumber / batteryOtherIdentificationElement"
            ),
            "none stated: {msg}"
        );

        data[field] = json!("X-1");
        let result = assess(&data);
        let msg = message(&result, INCOMPLETE).unwrap();
        assert!(
            !msg.contains("one of batteryModelId"),
            "{field} alone meets the point: {msg}"
        );

        // Blank or null states nothing.
        for empty in [json!("  "), json!(null)] {
            data[field] = empty;
            let result = assess(&data);
            assert!(
                message(&result, INCOMPLETE)
                    .unwrap()
                    .contains("one of batteryModelId"),
                "{field} empty"
            );
        }
    }
}

/// A member of an object is named by its dotted path, and is absent when the object or the
/// member is: the ten waste items are owed one by one, and one stated item takes only itself
/// off the list.
#[test]
fn a_waste_item_is_owed_by_its_own_path() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    let message = |data: &serde_json::Value| {
        BatteryPlugin
            .calculate_metrics(data, &PluginContext::default())
            .unwrap()
            .warnings
            .into_iter()
            .find(|w| w.code == "battery.annex_xiii.mandatory_content_incomplete")
            .expect("content is missing")
            .message
    };
    let none = message(&data);
    assert!(
        none.contains("wasteBatteryManagement.endUserRoleInWastePrevention")
            && none.contains("wasteBatteryManagement.batterySubstancesImpact"),
        "{none}"
    );

    data["wasteBatteryManagement"] =
        json!({ "endUserRoleInWastePrevention": { "en-IE": "Avoid damage." } });
    let one = message(&data);
    assert!(
        !one.contains("wasteBatteryManagement.endUserRoleInWastePrevention"),
        "{one}"
    );
    assert!(
        one.contains("wasteBatteryManagement.separateCollectionPoints"),
        "{one}"
    );
    // The superseded text names no item and takes none off the list.
    data["wasteBatteryInformation"] = json!("Return to a collection point.");
    assert!(message(&data).contains("wasteBatteryManagement.takeBackCollectionPoints"));
}

/// Text that is only whitespace states nothing, so a mandatory path holding it is listed as
/// missing, as an absent one is.
#[test]
fn a_blank_mandatory_text_is_listed_as_missing() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["manufacturingPlace"] = json!("   ");
    data["extinguishingAgent"] = json!(null);
    // A text keyed by language states nothing with no entry, or with only blank texts.
    data["cycleLifeReferenceTest"] = json!({});
    data["wasteBatteryManagement"] = json!({ "separateCollectionPoints": { "en-IE": "\t" } });
    let message = assess(&data)
        .warnings
        .into_iter()
        .find(|w| w.code == "battery.annex_xiii.mandatory_content_incomplete")
        .expect("content is missing")
        .message;
    assert!(message.contains("manufacturingPlace"), "{message}");
    assert!(message.contains("extinguishingAgent"), "{message}");
    assert!(message.contains("cycleLifeReferenceTest"), "{message}");
    assert!(
        message.contains("wasteBatteryManagement.separateCollectionPoints"),
        "{message}"
    );
}

/// The three prose keys are owed by language, and the plain-text key beside each states
/// nothing the table reads: it neither satisfies the row nor is reported as not to be filled.
#[test]
fn the_prose_keys_are_owed_by_language_and_their_legacy_keys_are_not_warned() {
    const KEYS: [&str; 3] = [
        "extinguishingAgent",
        "cycleLifeReferenceTest",
        "notInUseTemperatureRangeTest",
    ];
    let incomplete = |data: &serde_json::Value| {
        BatteryPlugin
            .calculate_metrics(data, &PluginContext::default())
            .unwrap()
            .warnings
            .into_iter()
            .find(|w| w.code == "battery.annex_xiii.mandatory_content_incomplete")
            .map(|w| w.message)
            .unwrap_or_default()
    };
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["usableExtinguishingAgent"] = json!("Dry powder");
    data["expectedLifetimeReferenceTest"] = json!("IEC 62660-1");
    data["notInUseTemperatureReferenceTest"] = json!("IEC 62660-1");
    let missing = incomplete(&data);
    for key in KEYS {
        assert!(missing.contains(key), "{key}: {missing}");
    }
    let result = assess(&data);
    for legacy in [
        "usableExtinguishingAgent",
        "expectedLifetimeReferenceTest",
        "notInUseTemperatureReferenceTest",
    ] {
        assert!(
            !codes(&result)
                .contains(&format!("battery.annex_xiii.{legacy}_not_applicable").as_str()),
            "{legacy} is optional and never barred"
        );
    }

    data["extinguishingAgent"] = json!({ "en-IE": "Dry powder" });
    data["cycleLifeReferenceTest"] = json!({ "en-IE": "IEC 62660-1" });
    data["notInUseTemperatureRangeTest"] = json!({ "en-IE": "IEC 62660-1" });
    let missing = incomplete(&data);
    for key in KEYS {
        assert!(!missing.contains(key), "{key}: {missing}");
    }
}

/// The guidance covers EV, LMT and industrial batteries and says nothing
/// about portable or SLI ones. Silence is not a requirement to invent.
#[test]
fn an_uncovered_category_is_not_warned() {
    let mut data = valid_battery();
    data["batteryType"] = json!("portable");
    let result = assess(&data);
    assert!(
        !codes(&result).contains(&"battery.annex_xiii.mandatory_content_incomplete"),
        "got: {:?}",
        codes(&result)
    );
}

/// The half of the table a completeness check can never see: a field the
/// guidance says must not be filled, that has been.
#[test]
fn a_field_the_guidance_bars_is_flagged_when_present() {
    let mut data = valid_battery();
    data["batteryType"] = json!("lmt");
    data["carbonFootprintClass"] = json!("B");
    let result = assess(&data);
    assert!(
        codes(&result).contains(&"battery.annex_xiii.carbonFootprintClass_not_applicable"),
        "got: {:?}",
        codes(&result)
    );

    // Absent, it is not mentioned — the finding is about the value, not the key.
    data.as_object_mut().unwrap().remove("carbonFootprintClass");
    let result = assess(&data);
    assert!(
        !codes(&result).contains(&"battery.annex_xiii.carbonFootprintClass_not_applicable"),
        "got: {:?}",
        codes(&result)
    );
}

/// The carbon footprint declaration of Annex XIII point 1(c) is guidance row 17, not to be
/// filled until the implementing act sets its format, in every category. A draft may state
/// it; the plugin reports it and the passport's gate refuses it. The legacy class beside it is barred as before.
#[test]
fn the_carbon_footprint_declaration_is_flagged_for_every_category() {
    for category in ["ev", "lmt", "industrial"] {
        let mut data = valid_battery();
        data["batteryType"] = json!(category);
        data["carbonFootprintDeclaration"] = json!({
            "carbonFootprintKgCo2ePerKwh": 52.4,
            "performanceClass": "B"
        });
        let result = assess(&data);
        assert!(
            codes(&result)
                .contains(&"battery.annex_xiii.carbonFootprintDeclaration_not_applicable"),
            "{category}: {:?}",
            codes(&result)
        );

        data.as_object_mut()
            .unwrap()
            .remove("carbonFootprintDeclaration");
        let result = assess(&data);
        assert!(
            !codes(&result)
                .contains(&"battery.annex_xiii.carbonFootprintDeclaration_not_applicable"),
            "{category}: absent, it is not mentioned"
        );
    }
}

/// A key holding `null` states nothing: the declaration is flagged when it is an object and
/// not when it is `null`, and the same holds for the other fields the table bars.
#[test]
fn a_barred_field_holding_null_is_not_flagged() {
    const CODE: &str = "battery.annex_xiii.carbonFootprintDeclaration_not_applicable";
    for category in ["ev", "lmt", "industrial"] {
        let mut data = valid_battery();
        data["batteryType"] = json!(category);

        data["carbonFootprintDeclaration"] = json!(null);
        let result = assess(&data);
        assert!(
            !codes(&result).contains(&CODE),
            "{category}: null states nothing: {:?}",
            codes(&result)
        );

        data["carbonFootprintDeclaration"] = json!({"carbonFootprintKgCo2ePerKwh": 52.4});
        let result = assess(&data);
        assert!(
            codes(&result).contains(&CODE),
            "{category}: an object is a declaration: {:?}",
            codes(&result)
        );
    }

    // Nor is a blank text a due diligence address.
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["placedOnMarketDate"] = json!("2027-02-18");
    data["dueDiligenceUrl"] = json!(" ");
    let result = assess(&data);
    assert!(!codes(&result).contains(&"battery.annex_xiii.dueDiligenceUrl_not_applicable"));

    let mut data = valid_battery();
    data["batteryType"] = json!("lmt");
    data["capacityThresholdForExhaustionPct"] = json!(null);
    data["co2ePerUnitKg"] = json!(null);
    let result = assess(&data);
    for code in [
        "battery.annex_xiii.capacityThresholdForExhaustionPct_not_applicable",
        "battery.annex_xiii.co2ePerUnitKg_not_applicable",
    ] {
        assert!(
            !codes(&result).contains(&code),
            "{code}: {:?}",
            codes(&result)
        );
    }
}

// ── Row 19: the due diligence report, by date and Art. 47 ────────────────

fn message<'a>(result: &'a PluginResult, code: &str) -> Option<&'a str> {
    result
        .warnings
        .iter()
        .find(|w| w.code == code)
        .map(|w| w.message.as_str())
}

/// Without a placing date, whether the report is owed has no answer, and the
/// finding says which fact is missing and what waits on it.
#[test]
fn a_missing_placing_date_is_named_with_what_waits_on_it() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    let result = assess(&data);
    let msg = message(&result, "battery.annex_xiii.placedOnMarketDate_missing")
        .unwrap_or_else(|| panic!("got: {:?}", codes(&result)));
    assert!(msg.contains("dueDiligenceUrl"), "{msg}");
    // No date was given, and the passport may still state one when it is
    // published, so the finding must not promise a refusal that will not be made.
    assert!(
        msg.contains("unless the passport itself states the date"),
        "{msg}"
    );
}

#[test]
fn from_the_date_the_report_is_owed_by_a_declared_subject() {
    let mut data = valid_battery();
    data["batteryType"] = json!("lmt");
    data["placedOnMarketDate"] = json!("2028-08-18");

    // Undeclared: the operator is asked, not excused. The declaration has no
    // second home, so this refusal is unconditional.
    let result = assess(&data);
    let msg = message(
        &result,
        "battery.annex_xiii.dueDiligenceOperatorScope_missing",
    )
    .unwrap_or_else(|| panic!("got: {:?}", codes(&result)));
    assert!(
        msg.contains("publishing will be refused until it is stated"),
        "{msg}"
    );

    data["dueDiligenceOperatorScope"] = json!("subject");
    let result = assess(&data);
    let msg = message(&result, "battery.annex_xiii.mandatory_content_incomplete").unwrap();
    assert!(msg.contains("dueDiligenceUrl"), "{msg}");

    data["dueDiligenceOperatorScope"] = json!("belowTurnoverThreshold");
    let result = assess(&data);
    let msg = message(&result, "battery.annex_xiii.mandatory_content_incomplete").unwrap();
    assert!(
        !msg.contains("dueDiligenceUrl"),
        "Art. 47 exempts it: {msg}"
    );
}

/// Art. 47's second paragraph needs no date, so a second-life battery is not
/// asked for one on this row's account.
#[test]
fn a_second_life_battery_is_not_asked_for_a_date() {
    let mut data = valid_battery();
    data["batteryType"] = json!("ev");
    data["batteryStatus"] = json!("repurposed");
    let result = assess(&data);
    assert!(
        !codes(&result).contains(&"battery.annex_xiii.placedOnMarketDate_missing"),
        "got: {:?}",
        codes(&result)
    );
}

/// The passport carries the report's address from 18 August 2028, and Art. 48(1) applies
/// the due diligence obligations from 18 August 2027. Before the passport's date the field is
/// not to be filled, on either side of the date of the duty, and no declaration is asked for.
#[test]
fn before_the_date_the_report_is_not_to_be_filled() {
    for placed in [
        "2027-02-18",
        "2027-08-17",
        "2027-08-18",
        "2028-03-01",
        "2028-08-17",
    ] {
        let mut data = valid_battery();
        data["batteryType"] = json!("ev");
        data["placedOnMarketDate"] = json!(placed);
        data["dueDiligenceUrl"] = json!("https://example.invalid/report");
        let result = assess(&data);
        assert!(
            codes(&result).contains(&"battery.annex_xiii.dueDiligenceUrl_not_applicable"),
            "{placed}: {:?}",
            codes(&result)
        );
        assert!(
            !codes(&result).contains(&"battery.annex_xiii.dueDiligenceOperatorScope_missing"),
            "{placed}: no declaration is asked for before the date"
        );
    }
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

/// Article 13(4) exempts no battery from the symbol, so a no is announced as a refusal.
#[test]
fn a_marking_requirement_that_is_not_met_is_announced() {
    for (statement, announced) in [(json!(false), true), (json!(true), false)] {
        let mut data = valid_battery();
        data["batteryType"] = json!("ev");
        data["separateCollectionSymbolApplied"] = statement.clone();
        let result = assess(&data);
        let found =
            codes(&result).contains(&"battery.annex_xiii.separateCollectionSymbolApplied_false");
        assert_eq!(found, announced, "{statement}");
    }
}
