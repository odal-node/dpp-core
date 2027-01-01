//! From v3.0.0 on a critical raw material is stated by its code.

use super::super::super::common::CriticalRawMaterial;
use super::super::cross_field::cross_field_errors;
use super::super::*;

fn refusals(chemistry: BatteryChemistries, materials: &[&str]) -> Vec<(String, String)> {
    let battery = BatteryData {
        battery_chemistry: chemistry,
        critical_raw_materials: Some(
            materials
                .iter()
                .map(|name| CriticalRawMaterial {
                    name: (*name).to_owned(),
                    cas_number: None,
                    weight_grams: None,
                    country_of_origin: None,
                })
                .collect(),
        ),
        ..crate::test_support::sample_battery_data()
    };
    cross_field_errors(&battery)
        .into_iter()
        .map(|error| (error.field, error.message))
        .collect()
}

fn listed() -> BatteryChemistries {
    BatteryChemistries::new(vec![BatteryChemistry::Nmc]).expect("one chemistry")
}

#[test]
fn a_material_is_stated_by_its_code() {
    assert!(refusals(listed(), &["cobalt", "cokingCoal", "nickelBatteryGrade"]).is_empty());
    assert!(refusals(listed(), &[]).is_empty());

    let refused = refusals(
        listed(),
        &["cobalt", "Coking coal", "natural graphite", "Lithium"],
    );
    let expected = [(1, "cokingCoal"), (2, "graphite"), (3, "lithium")];
    assert_eq!(refused.len(), expected.len(), "{refused:?}");
    for ((field, message), (at, code)) in refused.iter().zip(expected) {
        assert_eq!(*field, format!("/criticalRawMaterials/{at}/name"));
        assert!(message.contains(&format!("write '{code}'")), "{message}");
    }
}

/// Plain nickel is not battery-grade nickel, so the author is not told that it is.
#[test]
fn a_material_that_is_not_on_the_list_is_refused_without_a_guess() {
    for name in ["nickel", "none", "unobtanium", ""] {
        let refused = refusals(listed(), &[name]);
        assert_eq!(refused.len(), 1, "{name}");
        assert!(refused[0].1.contains("is not on the"), "{:?}", refused[0]);
    }
}

/// The names were free text then, and a signed passport cannot change them.
#[test]
fn a_battery_from_before_v3_is_not_asked_for_the_codes() {
    let earlier = BatteryChemistries::from_earlier_text("NMC");
    assert!(refusals(earlier, &["Coking coal", "nickel"]).is_empty());
}
