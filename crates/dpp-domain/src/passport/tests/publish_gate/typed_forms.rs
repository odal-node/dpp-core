//! The publish gate on the typed forms battery schema v2.12.0 added: a superseded key
//! does not stand in for its successor, and an absent waste item is named by its own
//! pointer.

use super::battery_content::{battery_field, publishable_battery, refusal_paths};
use crate::product_group::BatteryType;
use crate::status::PassportStatus;

/// A record that states only the keys it had before v2.12.0 still reads, and is
/// refused at first publish for what the typed forms would have said.
#[test]
fn a_battery_with_only_the_superseded_keys_is_refused_for_the_typed_forms() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.eu_declaration_of_conformity = Some("https://example.invalid/doc".into());
        b.eu_declaration_of_conformity_document = None;
        b.disassembly_instructions_url = Some("https://example.invalid/dismantling".into());
        b.dismantling_information_document = None;
        b.waste_battery_information = Some("Return to a collection point.".into());
        b.waste_battery_management = None;
        b.hazard_symbol = Some(crate::product_group::HazardSymbol::Lead);
        b.safety_measures = Some("Do not puncture".into());
        b.safety_measures_document = None;
        b.test_report_results = Some("Report 42: pass".into());
        b.test_report_document = None;
    });
    let paths = refusal_paths(&p);
    for expected in [
        "/productGroupData/euDeclarationOfConformityDocument",
        "/productGroupData/dismantlingInformationDocument",
        "/productGroupData/safetyMeasuresDocument",
        "/productGroupData/testReportDocument",
        "/productGroupData/wasteBatteryManagement/endUserRoleInWastePrevention",
        "/productGroupData/wasteBatteryManagement/batterySubstancesImpact",
    ] {
        assert!(paths.iter().any(|p| p == expected), "{expected}: {paths:?}");
    }
    // Ten items and four documents; nothing the superseded keys would have said.
    assert_eq!(paths.len(), 14, "{paths:?}");
    p.transition_to(PassportStatus::Published)
        .expect_err("the superseded keys are not the typed forms");
    assert!(!p.retention_locked);
}

#[test]
fn one_absent_waste_item_is_named_alone() {
    let mut p = publishable_battery(BatteryType::Industrial);
    battery_field(&mut p, |b| {
        if let Some(management) = b.waste_battery_management.as_mut() {
            management.separate_collection_points = None;
        }
    });
    assert_eq!(
        refusal_paths(&p),
        ["/productGroupData/wasteBatteryManagement/separateCollectionPoints"]
    );
}

#[test]
fn a_symbol_list_is_never_owed() {
    let mut p = publishable_battery(BatteryType::Lmt);
    battery_field(&mut p, |b| b.chemical_symbols = None);
    p.transition_to(PassportStatus::Published)
        .expect("the symbol is owed only where one applies");
}

/// A point owed through one field is not owed again through the optional field beside it:
/// a battery that states neither the spare parts document nor the plain-text composition
/// publishes.
#[test]
fn the_optional_fields_beside_an_owed_point_are_not_demanded() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.spare_parts_document = None;
        b.detailed_composition = None;
    });
    p.transition_to(PassportStatus::Published)
        .expect("points 2(a) and 2(b) are owed through the structured fields");
}

/// A draft is never upcast on a read, so one that declares v2.11.0 can be handed a key
/// only v2.12.0 knows. A served view drops a key the declared version does not classify,
/// so publishing it would leave the key out of what readers receive: first publish
/// refuses, and says to declare the version the data was written for.
#[test]
fn a_draft_carrying_a_newer_key_than_the_version_it_declares_is_refused() {
    let mut p = publishable_battery(BatteryType::Ev);
    p.schema_version = "2.11.0".into();
    let err = p
        .transition_to(PassportStatus::Published)
        .expect_err("the data carries keys v2.11.0 does not have");
    let paths = match &err {
        crate::error::dpp::DppError::Validation(v) => v
            .errors
            .iter()
            .map(|e| e.field.as_str())
            .collect::<Vec<_>>(),
        other => panic!("a validation error, not {other}"),
    };
    assert_eq!(paths.first(), Some(&"/schemaVersion"), "{paths:?}");
    assert!(err.to_string().contains("declare the version"), "{err}");
    assert!(!p.retention_locked, "a refused publish must not lock");
    assert_eq!(p.status, PassportStatus::Draft);
    // Nothing was rewritten: the declared version is what it was.
    assert_eq!(p.schema_version, "2.11.0");

    // Declared as written, it publishes.
    p.schema_version = crate::test_support::current_schema_version("battery");
    p.transition_to(PassportStatus::Published)
        .expect("declared as the data was written for");
}

/// A declared version the registry has no schema for is refused, not skipped.
#[test]
fn an_unknown_declared_version_is_refused() {
    let mut p = publishable_battery(BatteryType::Ev);
    p.schema_version = "9.9.9".into();
    p.transition_to(PassportStatus::Published)
        .expect_err("there is no schema to hold the data to");
}

/// The check is made once, at first publish: a document already published is not judged
/// again against the version it declares.
#[test]
fn a_republish_is_not_held_to_the_declared_version_again() {
    let mut p = publishable_battery(BatteryType::Ev);
    p.transition_to(PassportStatus::Published)
        .expect("publishes");
    p.transition_to(PassportStatus::Suspended)
        .expect("suspends");
    p.schema_version = "2.11.0".into();
    p.transition_to(PassportStatus::Published)
        .expect("a republish is not re-gated");
}

/// Text that is only whitespace states nothing, so a mandatory path holding it is absent: a
/// blank waste item, and a string field that was mandatory before v2.12.0.
#[test]
fn a_mandatory_text_that_is_only_whitespace_is_absent() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        if let Some(management) = b.waste_battery_management.as_mut() {
            management.take_back_collection_points = Some("  \t\n".into());
        }
        b.usable_extinguishing_agent = Some("   ".into());
    });
    let paths = refusal_paths(&p);
    assert_eq!(
        paths,
        [
            "/productGroupData/usableExtinguishingAgent",
            "/productGroupData/wasteBatteryManagement/takeBackCollectionPoints",
        ],
        "{paths:?}"
    );
    let message = p.check_mandatory_content().unwrap_err().to_string();
    assert!(message.contains("absent or blank"), "{message}");
    assert!(!p.retention_locked);

    // Stating them publishes.
    battery_field(&mut p, |b| {
        if let Some(management) = b.waste_battery_management.as_mut() {
            management.take_back_collection_points = Some("Retailers.".into());
        }
        b.usable_extinguishing_agent = Some("Class D dry powder".into());
    });
    p.transition_to(PassportStatus::Published)
        .expect("stated, so present");
}
