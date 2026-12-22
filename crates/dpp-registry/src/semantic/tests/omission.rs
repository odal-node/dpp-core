//! The elements left out, and the reason each one is.

use dpp_domain::{Granularity, Passport};
use serde_json::{Value, json};

use super::common::{passport, passport_with, with_field};
use crate::semantic::envelope::settle_granularity;
use crate::semantic::{AccessLevel, BatteryProjection, Omitted, Subgroup, project_battery};

pub(super) fn project(passport: &Passport) -> BatteryProjection {
    project_battery(passport).expect("the battery projects")
}

pub(super) fn omitted<'a>(
    projection: &'a BatteryProjection,
    level: AccessLevel,
    element: &str,
) -> &'a Omitted {
    projection
        .omitted
        .iter()
        .find(|o| o.level == level && o.element == element)
        .unwrap_or_else(|| panic!("`{element}` is not listed as omitted at {}", level.key()))
}

pub(super) fn is_emitted(
    projection: &BatteryProjection,
    level: AccessLevel,
    element: &str,
) -> bool {
    projection.documents[&level]
        .as_object()
        .is_some_and(|object| object.contains_key(element))
}

#[test]
fn the_content_specifications_are_left_out_at_every_level_when_none_is_recorded() {
    for category in ["ev", "industrial", "lmt"] {
        let mut passport = passport(category);
        passport.content_specifications.clear();
        let projection = project(&passport);
        for level in AccessLevel::ALL {
            let reason = omitted(&projection, level, "contentSpecificationIds").reason;
            assert_eq!(reason, "no content specification is recorded");
            assert!(!is_emitted(&projection, level, "contentSpecificationIds"));
        }
    }
}

#[test]
fn the_waste_information_is_left_out_whole_and_item_by_item_for_want_of_a_language() {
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
    // Whether core holds the ten items or only the one legacy text, the model's
    // language-keyed items are not stated, because core records no language.
    let items = json!({ "wasteBatteryManagement": {
        "endUserRoleInWastePrevention": "Avoid damage.",
        "batterySubstancesImpact": "Lithium can harm waters."
    } });
    for data in [
        super::common::battery("ev"),
        super::common::with_fields("ev", items),
    ] {
        let projection = project(&passport_with(data));
        for element in std::iter::once("wasteBatteryPreventionManagementInfo".to_owned())
            .chain(ITEMS.map(|item| format!("wasteBatteryPreventionManagementInfo.{item}")))
        {
            let reason = omitted(&projection, AccessLevel::Pub, &element).reason;
            assert!(reason.contains("language"), "{element}: {reason}");
        }
        assert!(!is_emitted(
            &projection,
            AccessLevel::Pub,
            "wasteBatteryPreventionManagementInfo"
        ));
    }
}

#[test]
fn the_self_discharge_set_is_left_out_where_no_series_is_recorded() {
    for category in ["lmt", "industrial"] {
        for series in [json!(null), json!([])] {
            let projection = project(&passport_with(with_field(
                category,
                "stateOfHealth",
                json!({
                    "parameterSet": "stationaryOrLmt",
                    "remainingCapacityPct": 91.0,
                    "selfDischargeRatePctPerMonth": 1.2,
                    "selfDischargeRateSeries": series
                }),
            )));
            let reason = omitted(&projection, AccessLevel::Res3, "selfDischargingRateSet").reason;
            assert_eq!(reason, "no dated self-discharge rate is recorded");
            assert!(!is_emitted(
                &projection,
                AccessLevel::Res3,
                "selfDischargingRateSet"
            ));
        }
    }
}

#[test]
fn a_language_keyed_text_is_left_out_until_core_holds_a_language() {
    let projection = project(&passport("ev"));
    for (level, element) in [
        (AccessLevel::Pub, "extinguishingAgent"),
        (AccessLevel::Pub, "notInUseTemperatureRange"),
        (AccessLevel::Pub, "cycleLifeReferenceTest"),
        (AccessLevel::Res1, "detailedComposition"),
        (AccessLevel::Res3, "negativeEvents"),
    ] {
        let reason = omitted(&projection, level, element).reason;
        assert!(reason.contains("language"), "{element}: {reason}");
        assert!(!is_emitted(&projection, level, element), "{element}");
    }
}

#[test]
fn a_typed_resource_is_left_out_where_core_holds_only_a_bare_reference() {
    // The record carries the bare links and texts of the earlier schema versions and no typed
    // reference: no content type is invented from them.
    let projection = project(&passport("ev"));
    for (level, element) in [
        (AccessLevel::Pub, "euDeclarationOfConformity"),
        (AccessLevel::Res1, "sparePartReplacementDetails"),
        (AccessLevel::Res1, "dismantlingInformation"),
        (AccessLevel::Res1, "safetyMeasures"),
        (AccessLevel::Res2, "complianceTestReportResults"),
    ] {
        let reason = omitted(&projection, level, element).reason;
        assert!(
            reason.contains("typed document reference"),
            "{element}: {reason}"
        );
        assert!(reason.contains("never invented"), "{element}: {reason}");
        assert!(!is_emitted(&projection, level, element), "{element}");
    }
}

#[test]
fn a_cycle_count_and_histograms_are_left_out_where_none_is_recorded() {
    // The record states a full cycle count and the dated readings, and nothing of its own for
    // the model's two counts and two histograms, which are not made from them.
    let projection = project(&passport_with(with_field(
        "ev",
        "usageHistory",
        json!({
            "chargeDischargeCycles": 412,
            "operatingConditions": [
                { "recordedAt": "2026-06-01T00:00:00Z", "temperatureC": 21.5 }
            ],
            "stateOfCharge": [
                { "recordedAt": "2026-06-01T00:00:00Z", "stateOfChargePct": 80.0 }
            ]
        }),
    )));
    for (element, reason) in [
        (
            "numberOfChargingCycles",
            "the number of charging cycles is not recorded as a count of its own",
        ),
        (
            "numberOfDischargingCycles",
            "the number of discharging cycles is not recorded as a count of its own",
        ),
        (
            "environmentalConditionHistogramSet",
            "no histogram is recorded for this battery, and the dated readings are never turned into bins",
        ),
        (
            "stateOfChargeHistogram",
            "no histogram is recorded for this battery, and the dated readings are never turned into bins",
        ),
    ] {
        assert_eq!(
            omitted(&projection, AccessLevel::Res3, element).reason,
            reason,
            "{element}"
        );
        assert!(
            !is_emitted(&projection, AccessLevel::Res3, element),
            "{element}"
        );
    }
}

#[test]
fn the_cycle_life_discharge_rate_is_left_out_because_core_has_no_field() {
    let projection = project(&passport("ev"));
    let reason = omitted(&projection, AccessLevel::Pub, "cycleLifeDischargeCRate").reason;
    assert!(reason.contains("no field"), "{reason}");
}

#[test]
fn a_restricted_document_carries_no_core_keys() {
    let projection = project(&passport("ev"));
    for level in [AccessLevel::Res1, AccessLevel::Res2, AccessLevel::Res3] {
        let object = projection.documents[&level].as_object().expect("an object");
        for key in [
            "digitalProductPassportId",
            "uniqueProductIdentifier",
            "dppStatus",
            "lastUpdate",
        ] {
            assert!(!object.contains_key(key), "{key} at {}", level.key());
        }
    }
}

/// The path for a catalog that fixes no level, kept for robustness: today's
/// catalog always fixes one for batteries, so the rule is checked on its own.
#[test]
fn granularity_is_the_passports_own_when_the_act_fixes_none_and_left_out_when_neither_does() {
    assert_eq!(
        settle_granularity(Some(Granularity::Batch), None),
        Ok(Some(Granularity::Batch))
    );
    assert_eq!(settle_granularity(None, None), Ok(None));
}

#[test]
fn a_responsible_operator_left_out_is_listed_as_the_registrant() {
    let mut passport = passport("ev");
    passport.responsible_operator = None;
    let projection = project(&passport);
    omitted(&projection, AccessLevel::Pub, "registrantIdentity");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "registrantIdentity"
    ));
}

#[test]
fn a_battery_identification_without_a_serial_or_a_model_and_batch_pair_is_left_out() {
    let mut passport = passport("ev");
    passport.serial_number = None;
    passport.batch_id = None;
    let projection = project(&passport);
    omitted(&projection, AccessLevel::Pub, "batteryIdentification");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "batteryIdentification"
    ));
}

#[test]
fn a_state_of_health_set_of_the_other_subgroup_is_left_out() {
    // An electric-vehicle battery holding the stationary set states no certified energy.
    let projection = project(&passport_with(with_field(
        "ev",
        "stateOfHealth",
        json!({
            "parameterSet": "stationaryOrLmt",
            "remainingCapacityPct": 90.0,
            "selfDischargeRatePctPerMonth": 1.0
        }),
    )));
    assert_eq!(projection.subgroup, Subgroup::Evb);
    omitted(&projection, AccessLevel::Res3, "stateOfCertifiedEnergy");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Res3,
        "stateOfCertifiedEnergy"
    ));
}

#[test]
fn an_optional_element_core_does_not_hold_is_listed_not_invented() {
    let projection = project(&passport_with(with_field(
        "ev",
        "commercialWarrantyPeriodMonths",
        Value::Null,
    )));
    let reason = omitted(&projection, AccessLevel::Pub, "commercialWarrantyPeriod").reason;
    assert!(reason.contains("warranty"), "{reason}");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "commercialWarrantyPeriod"
    ));
}

#[test]
fn the_remaining_capacity_and_power_are_left_out_where_only_percentages_are_stored() {
    // The model asks for these two in ampere hours and in watts. A percentage is never turned
    // into either unit, so a record that states the percentages alone states neither.
    for category in ["industrial", "lmt"] {
        let projection = project(&passport_with(with_field(
            category,
            "stateOfHealth",
            json!({
                "parameterSet": "stationaryOrLmt",
                "remainingCapacityPct": 91.0,
                "remainingPowerCapabilityPct": 88.0,
                "selfDischargeRatePctPerMonth": 1.2
            }),
        )));
        for (element, reason) in [
            (
                "remainingCapacity",
                "the remaining capacity is not recorded in ampere hours, and is never computed from the percentage",
            ),
            (
                "remainingPowerCapability",
                "the remaining power capability is not recorded in watts, and is never computed from the percentage",
            ),
        ] {
            assert_eq!(
                omitted(&projection, AccessLevel::Res3, element).reason,
                reason,
                "{element}"
            );
            assert!(
                !is_emitted(&projection, AccessLevel::Res3, element),
                "{element}"
            );
        }
    }
}

pub(super) fn is_listed(projection: &BatteryProjection, level: AccessLevel, element: &str) -> bool {
    projection
        .omitted
        .iter()
        .any(|o| o.level == level && o.element == element)
}

#[test]
fn a_manufacturer_without_a_trade_name_lists_the_trade_name_as_omitted() {
    const TRADE_NAME: &str = "manufacturerIdentification.manufacturerTradeName";

    for absent in [None, Some("   ".to_owned())] {
        let mut passport = passport("ev");
        passport.manufacturer.registered_trade_name = absent;
        let projection = project(&passport);
        let reason = omitted(&projection, AccessLevel::Pub, TRADE_NAME).reason;
        assert!(reason.contains("trade name"), "{reason}");
        let identification = &projection.documents[&AccessLevel::Pub]["manufacturerIdentification"];
        assert_eq!(
            identification["manufacturerName"],
            json!("Example Cell Works Ltd.")
        );
        assert!(identification.get("manufacturerTradeName").is_none());
    }

    let projection = project(&passport("ev"));
    assert!(!is_listed(&projection, AccessLevel::Pub, TRADE_NAME));
    assert_eq!(
        projection.documents[&AccessLevel::Pub]["manufacturerIdentification"]["manufacturerTradeName"],
        json!("ExampleCell")
    );
}

#[test]
fn a_battery_identification_without_a_serial_lists_the_serial_as_omitted() {
    let mut passport = passport("ev");
    passport.serial_number = None;
    let projection = project(&passport);
    let reason = omitted(
        &projection,
        AccessLevel::Pub,
        "batteryIdentification.serialNumber",
    )
    .reason;
    assert!(reason.contains("serial number"), "{reason}");
    let identification = &projection.documents[&AccessLevel::Pub]["batteryIdentification"];
    assert!(identification.get("modelIdentifier").is_some());
    assert!(identification.get("batchNumber").is_some());
    assert!(identification.get("serialNumber").is_none());
    for element in ["modelIdentifier", "batchNumber"] {
        assert!(
            !is_listed(
                &projection,
                AccessLevel::Pub,
                &format!("batteryIdentification.{element}")
            ),
            "{element}"
        );
    }
}

#[test]
fn a_serial_only_battery_identification_lists_the_model_and_the_batch_as_omitted() {
    let mut passport = passport_with(with_field("ev", "batteryModelId", Value::Null));
    passport.batch_id = None;
    let projection = project(&passport);
    for element in ["modelIdentifier", "batchNumber"] {
        omitted(
            &projection,
            AccessLevel::Pub,
            &format!("batteryIdentification.{element}"),
        );
    }
    let identification = &projection.documents[&AccessLevel::Pub]["batteryIdentification"];
    assert_eq!(identification, &json!({ "serialNumber": "SN-0001" }));
    assert!(!is_listed(
        &projection,
        AccessLevel::Pub,
        "batteryIdentification.serialNumber"
    ));
}

#[test]
fn a_model_without_a_batch_and_a_batch_without_a_model_each_list_both_members() {
    let mut no_batch = passport("ev");
    no_batch.batch_id = None;
    let mut no_model = passport_with(with_field("ev", "batteryModelId", Value::Null));
    no_model.serial_number = None;
    for passport in [no_batch, no_model] {
        let projection = project(&passport);
        let listed = projection
            .omitted
            .iter()
            .filter(|o| {
                o.element == "batteryIdentification.modelIdentifier"
                    || o.element == "batteryIdentification.batchNumber"
            })
            .count();
        assert_eq!(listed, 2);
    }
}

#[test]
fn a_trade_mark_core_does_not_hold_is_listed_not_invented() {
    let mut passport = passport("ev");
    passport.manufacturer.registered_trade_mark = None;
    let projection = project(&passport);
    let reason = omitted(
        &projection,
        AccessLevel::Pub,
        "manufacturerIdentification.manufacturerTrademark",
    )
    .reason;
    assert!(reason.contains("trade mark"), "{reason}");
}

#[test]
fn a_recorded_trade_mark_is_not_listed_as_omitted() {
    let projection = project(&passport("ev"));
    assert!(!projection.omitted.iter().any(|o| o.element
        == "manufacturerIdentification.manufacturerTrademark"
        && o.level == AccessLevel::Pub));
}
