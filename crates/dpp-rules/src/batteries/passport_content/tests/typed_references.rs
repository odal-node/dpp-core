//! The rows the typed document references, the ten waste items, the symbol list and the
//! detailed composition added, and the ones they retired.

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
fn each_typed_document_and_the_detailed_composition_is_mandatory_for_every_category() {
    for field in [
        "euDeclarationOfConformityDocument",
        "dismantlingInformationDocument",
        "sparePartsDocument",
        "safetyMeasuresDocument",
        "testReportDocument",
        "detailedComposition",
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

/// These state content themselves and are not pointers to a document, so the typed
/// reference beside each did not retire them.
#[test]
fn the_keys_that_state_content_keep_their_rows() {
    for field in [
        "componentPartNumbers",
        "sparePartsContacts",
        "safetyMeasures",
        "testReportResults",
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
