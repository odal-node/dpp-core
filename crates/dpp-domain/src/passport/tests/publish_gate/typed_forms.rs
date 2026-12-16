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
