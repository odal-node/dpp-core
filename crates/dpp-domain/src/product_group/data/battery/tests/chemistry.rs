//! The chemistries a battery states: a list of codes, and the one text of earlier versions.

use dpp_rules::batteries::chemistry::LISTED_CHEMISTRIES;
use serde_json::{Value, json};

use super::super::*;
use crate::product_group::ProductGroupData;

fn read(value: Value) -> BatteryChemistries {
    serde_json::from_value(value).expect("the chemistries read")
}

/// A code is matched exactly, and any other text is kept as it was declared.
#[test]
fn a_chemistry_with_no_code_keeps_its_text() {
    let stated = json!(["lithiumIonNMC", "solid-state", "Lithiumionlfp"]);
    let chemistries = read(stated.clone());
    assert_eq!(
        chemistries.as_slice(),
        [
            BatteryChemistry::Nmc,
            BatteryChemistry::Other("solid-state".to_owned()),
            BatteryChemistry::Other("Lithiumionlfp".to_owned()),
        ]
    );
    assert_eq!(serde_json::to_value(&chemistries).unwrap(), stated);
}

/// Every chemistry on the list has a variant of its own, so none of them reads as `Other`.
#[test]
fn every_listed_chemistry_has_a_variant() {
    for listed in LISTED_CHEMISTRIES {
        let chemistry = BatteryChemistry::from(listed.code.to_owned());
        assert!(
            !matches!(chemistry, BatteryChemistry::Other(_)),
            "{}",
            listed.code
        );
        assert_eq!(chemistry.code(), listed.code);
    }
}

/// A signed passport cannot be rewritten, so the text of an earlier version comes back letter for
/// letter, and still says which chemistry it names.
#[test]
fn the_text_of_an_earlier_version_is_written_back_as_it_was() {
    for listed in LISTED_CHEMISTRIES {
        let Some(word) = listed.earlier_word else {
            continue;
        };
        let chemistries = read(json!(word));
        assert_eq!(chemistries.as_slice()[0].code(), listed.code, "{word}");
        assert_eq!(chemistries.as_written(), [word]);
        assert_eq!(serde_json::to_value(&chemistries).unwrap(), word);
    }
    // Those versions matched their words exactly, and kept any other text.
    for text in ["lfp", "Na-ion", "solid-state", "lithiumIonLFP", " ", ""] {
        let chemistries = read(json!(text));
        assert_eq!(
            chemistries.as_slice(),
            [BatteryChemistry::Other(text.to_owned())]
        );
        assert_eq!(serde_json::to_value(&chemistries).unwrap(), text);
    }
}

/// The two forms are different content under a signature, so they are not equal.
#[test]
fn a_text_and_a_list_of_the_same_chemistry_differ() {
    let (text, list) = (read(json!("LFP")), read(json!(["lithiumIonLFP"])));
    assert_eq!(text.as_slice(), list.as_slice());
    assert_ne!(text, list);
}

#[test]
fn a_list_is_refused_when_it_is_empty_or_holds_a_blank_or_a_repeat() {
    for (list, error) in [
        (json!([]), BatteryChemistriesError::Empty),
        (
            json!(["lithiumIonLFP", " "]),
            BatteryChemistriesError::Blank { at: 1 },
        ),
        (
            json!(["lithiumIonLFP", "solid-state", "lithiumIonLFP"]),
            BatteryChemistriesError::Repeated { at: 2 },
        ),
    ] {
        let refused = serde_json::from_value::<BatteryChemistries>(list.clone())
            .expect_err("the list is refused");
        assert_eq!(refused.to_string(), error.to_string(), "{list}");
    }
    assert!(serde_json::from_value::<BatteryChemistries>(json!(1)).is_err());
}

/// `Other` can hold any text, a code too. The list reads such an entry as the chemistry it names,
/// so what it accepts can be written and read back.
#[test]
fn a_code_given_as_another_chemistry_is_the_chemistry_it_names() {
    let other = |text: &str| BatteryChemistry::Other(text.to_owned());
    let list = BatteryChemistries::new(vec![other("lithiumIonLFP"), other("solid-state")])
        .expect("two chemistries");
    assert_eq!(
        list.as_slice(),
        [BatteryChemistry::Lfp, other("solid-state")]
    );
    assert_eq!(read(serde_json::to_value(&list).unwrap()), list);
    assert!(matches!(
        BatteryChemistries::new(vec![BatteryChemistry::Lfp, other("lithiumIonLFP")]),
        Err(BatteryChemistriesError::Repeated { at: 1 })
    ));
}

/// The refusals of a battery that states `chemistry`, at their fields.
fn refused(chemistry: Value) -> Vec<(String, String)> {
    let battery = BatteryData {
        battery_chemistry: read(chemistry),
        ..crate::test_support::sample_battery_data()
    };
    ProductGroupData::Battery(Box::new(battery))
        .cross_field_errors()
        .into_iter()
        .map(|error| (error.field, error.message))
        .collect()
}

/// An author who writes a listed chemistry in another way than its code is told the code. A read
/// is not refused for it, as a code the list gains later could match a passport that is signed.
#[test]
fn a_listed_chemistry_is_stated_by_its_code() {
    for (text, code) in [
        ("LFP", "lithiumIonLFP"),
        ("lithiumionlfp", "lithiumIonLFP"),
        ("lead-acid", "leadAcid"),
    ] {
        let errors = refused(json!(["solid-state", text]));
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, "/batteryChemistry/1");
        assert!(errors[0].1.contains(&format!("'{code}'")), "{errors:?}");
    }
    assert_eq!(refused(json!(["lithiumIonLFP", "solid-state"])), []);
    // An earlier version had its own words, so its text is not held to the codes.
    assert_eq!(refused(json!("LFP")), []);
}
