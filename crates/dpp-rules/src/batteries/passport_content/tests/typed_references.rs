//! The rows the typed document references, the ten waste items and the symbol list added,
//! and the ones they retired. Each Annex XIII point is owed once.

use super::super::super::battery_facts::BatteryFacts;
use super::super::*;
use alloc::vec::Vec;

const CATEGORIES: [&str; 3] = ["ev", "lmt", "industrial"];

const WASTE_ITEMS: [&str; 10] = [
    "wasteBatteryManagement.endUserRoleInWastePrevention",
    "wasteBatteryManagement.endUserRoleInSeparateCollection",
    "wasteBatteryManagement.separateCollectionPoints",
    "wasteBatteryManagement.takeBackCollectionPoints",
    "wasteBatteryManagement.preparationForReuseFacilities",
    "wasteBatteryManagement.preparationForRepurposingFacilities",
    "wasteBatteryManagement.wasteBatteryTreatmentFacilities",
    "wasteBatteryManagement.wasteBatterySafetyInstructions",
    "wasteBatteryManagement.batteryLabelSymbolMeaning",
    "wasteBatteryManagement.batterySubstancesImpact",
];

fn requirement(field: &str, category: &str) -> Requirement {
    annex_xiii_requirement(field, category, BatteryFacts::default())
}

/// Annex XIII point 1(s) is mandatory for every category, and the ten items it
/// split into each carry that, one row apiece.
#[test]
fn each_of_the_ten_waste_items_is_mandatory_for_every_category() {
    for category in CATEGORIES {
        for item in WASTE_ITEMS {
            assert_eq!(
                requirement(item, category),
                Requirement::Mandatory,
                "{item} for {category}"
            );
        }
        let owed: Vec<&str> = mandatory_fields(category, BatteryFacts::default()).collect();
        for item in WASTE_ITEMS {
            assert!(owed.contains(&item), "{item} is owed by {category}");
        }
    }
}

/// The block itself has no row: what is owed is each member, and a caller that asked
/// for the block would be answered `Unknown`, not given a verdict the rows do not state.
#[test]
fn the_waste_block_has_no_row_of_its_own() {
    for category in CATEGORIES {
        assert_eq!(
            requirement("wasteBatteryManagement", category),
            Requirement::Unknown
        );
    }
}

#[test]
fn each_typed_document_that_supersedes_a_key_is_mandatory_for_every_category() {
    for field in [
        "euDeclarationOfConformityDocument",
        "dismantlingInformationDocument",
        "safetyMeasuresDocument",
        "testReportDocument",
    ] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Mandatory,
                "{field} for {category}"
            );
        }
    }
}

/// The guidance says "cadmium or lead symbol if applicable", for the list as it did
/// for the single symbol.
#[test]
fn the_symbol_list_is_conditional_for_every_category() {
    for category in CATEGORIES {
        assert_eq!(
            requirement("chemicalSymbols", category),
            Requirement::Conditional
        );
    }
}

/// A superseded key keeps no row: both it and its successor would otherwise be owed,
/// and a battery would have to state the same thing twice. It still reads.
#[test]
fn a_superseded_key_has_no_row() {
    for field in [
        "euDeclarationOfConformity",
        "disassemblyInstructionsUrl",
        "wasteBatteryInformation",
        "hazardSymbol",
        "safetyMeasures",
        "testReportResults",
    ] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Unknown,
                "{field} for {category}"
            );
        }
    }
}

/// The part numbers and the contacts are the law's own words for point 2(b), and the
/// structured materials for point 2(a), so they keep their rows.
#[test]
fn the_keys_that_state_the_point_keep_their_rows() {
    for field in [
        "componentPartNumbers",
        "sparePartsContacts",
        "cathodeMaterial",
        "anodeMaterial",
        "electrolyteMaterial",
    ] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Mandatory,
                "{field} for {category}"
            );
        }
    }
}

/// A field that stands beside the one that owes a point states it a second time, and
/// would make a battery say it twice to publish. It is optional: no row, so no category
/// owes it.
#[test]
fn a_point_is_owed_once_so_the_fields_beside_it_are_never_mandatory() {
    for field in ["detailedComposition", "sparePartsDocument"] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Unknown,
                "{field} for {category}"
            );
        }
        let owed: Vec<&str> = mandatory_fields("ev", BatteryFacts::default()).collect();
        assert!(!owed.contains(&field), "{field}");
    }
    // Points 2(a) and 2(b) are owed through these, and 2(d) and 3 through their documents.
    for (point, owed) in [
        (
            "2(a)",
            ["cathodeMaterial", "anodeMaterial", "electrolyteMaterial"].as_slice(),
        ),
        (
            "2(b)",
            ["componentPartNumbers", "sparePartsContacts"].as_slice(),
        ),
        ("2(d)", ["safetyMeasuresDocument"].as_slice()),
        ("3", ["testReportDocument"].as_slice()),
    ] {
        for field in owed {
            for category in CATEGORIES {
                assert_eq!(
                    requirement(field, category),
                    Requirement::Mandatory,
                    "point {point}: {field} for {category}"
                );
            }
        }
    }
}
