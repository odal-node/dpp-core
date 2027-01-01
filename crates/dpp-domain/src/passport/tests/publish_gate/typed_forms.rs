//! The publish gate on the typed forms of the battery schema: a superseded key
//! does not stand in for its successor, and an absent waste item is named by its own
//! pointer.

use super::battery_content::{battery_field, publishable_battery, refusal_paths};
use crate::localized_text::LocalizedText;
use crate::product_group::BatteryType;
use crate::status::PassportStatus;

/// A record that states only the superseded keys still reads, and is
/// refused at first publish for what the typed forms would have said.
#[test]
fn a_battery_with_only_the_superseded_keys_is_refused_for_the_typed_forms() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.eu_declaration_of_conformity = Some("https://example.invalid/doc".into());
        b.eu_declaration_of_conformity_document =
            Some(crate::test_support::sample_document("declaration"));
        b.eu_declarations_of_conformity = None;
        b.disassembly_instructions_url = Some("https://example.invalid/dismantling".into());
        b.dismantling_information_document = None;
        b.waste_battery_information = Some("Return to a collection point.".into());
        b.waste_battery_management = None;
        b.hazard_symbol = Some(crate::product_group::HazardSymbol::Lead.into());
        b.safety_measures = Some("Do not puncture".into());
        b.safety_measures_document = None;
        b.test_report_results = Some("Report 42: pass".into());
        b.test_report_document = None;
    });
    let paths = refusal_paths(&p);
    for expected in [
        "/productGroupData/euDeclarationsOfConformity",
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

/// A point is owed once, through the key that states the format version 4 of the guidance
/// gives it. The key that loses the row is optional: a battery that leaves out the structured
/// composition, the part numbers and the contacts publishes, and one that states them publishes
/// too.
#[test]
fn the_keys_that_lost_their_rows_are_neither_demanded_nor_barred() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.cathode_material = None;
        b.anode_material = None;
        b.electrolyte_material = None;
        b.component_part_numbers = None;
        b.spare_parts_contacts = None;
    });
    assert_eq!(refusal_paths(&p), Vec::<String>::new());
    p.transition_to(PassportStatus::Published)
        .expect("points 46 and 47 are owed through their own keys");

    let p = publishable_battery(BatteryType::Industrial);
    assert_eq!(refusal_paths(&p), Vec::<String>::new());
}

/// Data point 41: Art. 13(4) exempts no battery from the symbol, so a battery that states the
/// requirement is not met is refused, as one that states nothing is. The text of the markings
/// is not the statement.
#[test]
fn the_symbol_statement_is_owed_and_a_no_is_refused() {
    for answer in [None, Some(false)] {
        let mut p = publishable_battery(BatteryType::Lmt);
        battery_field(&mut p, |b| {
            b.separate_collection_symbol_applied = answer;
            b.marking_information = Some("Separate collection symbol".into());
        });
        assert_eq!(
            refusal_paths(&p),
            ["/productGroupData/separateCollectionSymbolApplied"],
            "{answer:?}"
        );
    }
}

/// Data point 46, "[free text]": the detailed composition is owed as text. The structured
/// composition does not stand in for it, and text that is only whitespace states nothing.
#[test]
fn the_detailed_composition_is_owed_as_text() {
    let mut p = publishable_battery(BatteryType::Industrial);
    battery_field(&mut p, |b| b.detailed_composition = None);
    assert_eq!(
        refusal_paths(&p),
        ["/productGroupData/detailedComposition"],
        "the structured materials are still stated"
    );
    // A text that is only whitespace states nothing, and cannot be built.
    assert!(LocalizedText::new([("en-IE", "  \t")]).is_err());
}

/// Data point 47, "[web link(s) to the document(s) and corresponding integrities]": the
/// part numbers and the contacts are one point, given as links. The numbers and the contacts
/// do not stand in for them, and any one reference meets the point.
#[test]
fn the_spare_parts_documents_are_owed_and_any_one_meets_the_point() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| b.spare_parts_document = None);
    assert_eq!(
        refusal_paths(&p),
        ["/productGroupData/sparePartsDocument"],
        "the part numbers and the contacts are still stated"
    );
    battery_field(&mut p, |b| {
        b.spare_parts_document = Some(crate::test_support::sample_documents("spare-parts"));
    });
    assert_eq!(refusal_paths(&p), Vec::<String>::new());
    let several = crate::document::DocumentList::new(vec![
        crate::test_support::sample_document("spare-a"),
        crate::test_support::sample_document("spare-b"),
    ])
    .expect("two different references");
    battery_field(&mut p, |b| b.spare_parts_document = Some(several));
    p.transition_to(PassportStatus::Published)
        .expect("a list of several references is stated");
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
/// string field that was mandatory before v2.12.0. A blank text keyed by language cannot be
/// built, so a language-keyed item is absent or it states something.
#[test]
fn a_mandatory_text_that_is_only_whitespace_is_absent() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.manufacturing_place = Some("   ".into());
    });
    let paths = refusal_paths(&p);
    assert_eq!(paths, ["/productGroupData/manufacturingPlace"], "{paths:?}");
    let message = p.check_mandatory_content().unwrap_err().to_string();
    assert!(message.contains("absent or blank"), "{message}");
    assert!(!p.retention_locked);

    // Stating them publishes.
    battery_field(&mut p, |b| {
        b.manufacturing_place = Some("Stuttgart".into());
    });
    p.transition_to(PassportStatus::Published)
        .expect("stated, so present");
}

/// The extinguishing agent and the two reference tests are owed through the keys that state
/// them by language. The plain-text key each replaces stands in for nothing, and v3.0.0 has no
/// place for it, so a new passport leaves it out.
#[test]
fn the_prose_keys_are_owed_by_language_and_not_by_the_keys_they_replaced() {
    let mut p = publishable_battery(BatteryType::Ev);
    battery_field(&mut p, |b| {
        b.extinguishing_agent = None;
        b.cycle_life_reference_test = None;
        b.not_in_use_temperature_range_test = None;
        b.usable_extinguishing_agent = Some("Class D dry powder".into());
        b.expected_lifetime_reference_test = Some("IEC 62660-1:2018".into());
        b.not_in_use_temperature_reference_test = Some("IEC 62660-1:2018".into());
    });
    assert_eq!(
        refusal_paths(&p),
        [
            "/productGroupData/extinguishingAgent",
            "/productGroupData/cycleLifeReferenceTest",
            "/productGroupData/notInUseTemperatureRangeTest",
        ],
        "the plain text is not the text by language"
    );

    battery_field(&mut p, |b| {
        b.extinguishing_agent = Some(crate::test_support::sample_text("Class D dry powder"));
        b.cycle_life_reference_test = Some(crate::test_support::sample_text("IEC 62660-1:2018"));
        b.not_in_use_temperature_range_test =
            Some(crate::test_support::sample_text("IEC 62660-1:2018"));
    });
    p.transition_to(PassportStatus::Published)
        .expect_err("the current version has none of the replaced keys");
    battery_field(&mut p, |b| {
        b.usable_extinguishing_agent = None;
        b.expected_lifetime_reference_test = None;
        b.not_in_use_temperature_reference_test = None;
    });
    p.transition_to(PassportStatus::Published)
        .expect("the texts by language are what is owed");
}
