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
        // The three prose fields moved to a key that states the text by language.
        "usableExtinguishingAgent",
        "expectedLifetimeReferenceTest",
        "notInUseTemperatureReferenceTest",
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

/// Each data point is owed once, through the key that states the format version 4 of the
/// guidance gives it: a yes or a no for the symbol of Art. 13(4) (data point 41), free text
/// for the detailed composition (46), and web link(s) for the part numbers and the contacts
/// of sources for spares (47).
#[test]
fn the_key_that_states_the_format_of_the_point_is_mandatory_for_every_category() {
    for (point, field) in [
        ("41", "separateCollectionSymbolApplied"),
        ("46", "detailedComposition"),
        ("47", "sparePartsDocument"),
        ("48", "dismantlingInformationDocument"),
        ("49", "safetyMeasuresDocument"),
        ("50", "testReportDocument"),
    ] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Mandatory,
                "data point {point}: {field} for {category}"
            );
        }
        let owed: Vec<&str> = mandatory_fields("ev", BatteryFacts::default()).collect();
        assert!(owed.contains(&field), "{field}");
    }
}

/// A key a point moved away from loses its row and stays readable. Losing a row makes it
/// optional and never not-applicable, so a passport that states it is not refused for it,
/// and one that omits it is not either.
#[test]
fn a_key_a_point_moved_away_from_is_optional_and_never_barred() {
    for field in [
        "markingInformation",
        "cathodeMaterial",
        "anodeMaterial",
        "electrolyteMaterial",
        "componentPartNumbers",
        "sparePartsContacts",
    ] {
        for category in CATEGORIES {
            let verdict = requirement(field, category);
            assert_eq!(verdict, Requirement::Unknown, "{field} for {category}");
            assert!(verdict.permits_presence(), "{field} for {category}");
        }
        let owed: Vec<&str> = mandatory_fields("ev", BatteryFacts::default()).collect();
        assert!(!owed.contains(&field), "{field}");
        let present = [field];
        assert_eq!(
            fields_not_applicable(&present, "ev", BatteryFacts::default()).count(),
            0,
            "{field}"
        );
    }
}

/// The symbol statement is owed as a statement: either answer is one, which the gate reads
/// as a present key. The table only names the key.
#[test]
fn the_symbol_statement_has_the_row_of_the_marking_point() {
    for category in CATEGORIES {
        assert_eq!(
            requirement("separateCollectionSymbolApplied", category),
            Requirement::Mandatory
        );
    }
}

/// Data points 5 and 40 are optional in version 4, and the table has no optional level: a
/// field with no row is owed by no category and barred in none. The rated capacity of data
/// point 25 repeats data point 11, and has no row either: the Ah figure is owed through
/// `nominalCapacityAh`.
#[test]
fn optional_and_repeated_data_points_have_no_row() {
    for field in [
        "cycleLifeDischargeCRate",
        "ratedCapacityAh",
        "manufacturer.website",
        "manufacturer.email",
    ] {
        for category in CATEGORIES {
            assert_eq!(
                requirement(field, category),
                Requirement::Unknown,
                "{field} for {category}"
            );
        }
    }
    for category in CATEGORIES {
        assert_eq!(
            requirement("nominalCapacityAh", category),
            Requirement::Mandatory
        );
        assert_eq!(
            requirement("cycleLifeTestCRate", category),
            if category == "industrial" {
                Requirement::Conditional
            } else {
                Requirement::Mandatory
            }
        );
    }
}

/// The extinguishing agent and the two reference tests are owed through the keys that state
/// them by language, with the row the plain-text key had, and the plain-text key is optional
/// and never barred.
#[test]
fn the_prose_fields_are_owed_through_the_keys_that_state_them_by_language() {
    for category in CATEGORIES {
        assert_eq!(
            requirement("extinguishingAgent", category),
            Requirement::Mandatory
        );
        assert_eq!(
            requirement("notInUseTemperatureRangeTest", category),
            Requirement::Mandatory
        );
    }
    // The test of the cycle lifetime is conditional for an industrial battery, as the
    // lifetime in cycles is.
    assert_eq!(
        requirement("cycleLifeReferenceTest", "ev"),
        Requirement::Mandatory
    );
    assert_eq!(
        requirement("cycleLifeReferenceTest", "lmt"),
        Requirement::Mandatory
    );
    assert_eq!(
        requirement("cycleLifeReferenceTest", "industrial"),
        Requirement::Conditional
    );
    let owed: Vec<&str> = mandatory_fields("ev", BatteryFacts::default()).collect();
    for legacy in [
        "usableExtinguishingAgent",
        "expectedLifetimeReferenceTest",
        "notInUseTemperatureReferenceTest",
    ] {
        assert!(!owed.contains(&legacy), "{legacy}");
        assert!(
            requirement(legacy, "ev").permits_presence(),
            "{legacy} is never barred"
        );
    }
}
