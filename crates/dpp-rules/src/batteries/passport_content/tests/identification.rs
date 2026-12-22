//! Annex VI Part A point 2 and guidance data point 7: the battery is identified by a model
//! identification with a batch or serial number, *or* a product number, *or* another element.
//! The three keys are alternatives, so the table owes one of them and never all.

use super::super::super::battery_facts::BatteryFacts;
use super::super::*;
use alloc::vec::Vec;

const CATEGORIES: [&str; 3] = ["ev", "lmt", "industrial"];
const IDENTIFICATION: [&str; 3] = [
    "batteryModelId",
    "batteryProductNumber",
    "batteryOtherIdentificationElement",
];

#[test]
fn each_alternative_is_mandatory_by_name_for_every_category() {
    for field in IDENTIFICATION {
        for category in CATEGORIES {
            assert_eq!(
                annex_xiii_requirement(field, category, BatteryFacts::default()),
                Requirement::Mandatory,
                "{field} for {category}"
            );
        }
    }
}

/// No alternative is owed on its own, or a passport identified by a product number would be
/// refused for want of a model identifier.
#[test]
fn no_alternative_is_in_the_list_of_fields_owed_one_by_one() {
    for category in CATEGORIES {
        let owed: Vec<&str> = mandatory_fields(category, BatteryFacts::default()).collect();
        for field in IDENTIFICATION {
            assert!(!owed.contains(&field), "{field} for {category}");
        }
    }
}

#[test]
fn the_three_are_owed_as_one_group_in_every_category() {
    for category in CATEGORIES {
        let groups: Vec<&[&str]> =
            mandatory_alternatives(category, BatteryFacts::default()).collect();
        assert_eq!(groups, [IDENTIFICATION.as_slice()], "{category}");
    }
}

/// The guidance covers three categories, so for any other the table owes no group, as it
/// owes no field.
#[test]
fn a_category_the_guidance_does_not_cover_owes_no_group() {
    for category in ["portable", "starting-lighting-ignition", ""] {
        assert_eq!(
            mandatory_alternatives(category, BatteryFacts::default()).count(),
            0,
            "{category:?}"
        );
    }
}
