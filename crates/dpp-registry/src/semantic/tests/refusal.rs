//! The passports the projection refuses, and the error each one gets.

use dpp_domain::{Granularity, Passport};
use serde_json::json;

use super::common::{passport, passport_with, with_field};
use crate::semantic::envelope::settle_granularity;
use crate::semantic::{ProjectionError, project_battery};

fn refused(passport: &Passport) -> ProjectionError {
    project_battery(passport).expect_err("the projection refuses this passport")
}

#[test]
fn a_passport_without_battery_data_is_not_a_battery() {
    let mut passport = passport("ev");
    passport.product_group_data = None;
    assert_eq!(refused(&passport), ProjectionError::NotABattery);
}

#[test]
fn an_unread_battery_uses_the_no_typed_battery_refusal() {
    let mut passport = passport("ev");
    passport.product_group_data = Some(dpp_domain::ProductGroupData::Unread {
        product_group: dpp_domain::ProductGroup::Battery,
        payload: json!({
            "productGroup": "battery",
            "productIdentifier": { "scheme": "gs1", "gtin": "09506000134351" }
        }),
        reason: "GTIN check digit failed".to_owned(),
    });

    assert_eq!(refused(&passport), ProjectionError::NotABattery);
}

#[test]
fn portable_and_starting_lighting_ignition_batteries_have_no_subgroup() {
    assert_eq!(
        refused(&passport_with(with_field(
            "ev",
            "batteryType",
            json!("portable")
        ))),
        ProjectionError::NoSubgroup {
            category: "portable"
        }
    );
    assert_eq!(
        refused(&passport_with(with_field(
            "ev",
            "batteryType",
            json!("starting-lighting-ignition"),
        ))),
        ProjectionError::NoSubgroup {
            category: "starting-lighting-ignition"
        }
    );
}

#[test]
fn a_chemistry_with_no_concept_in_the_code_list_is_refused() {
    let other = passport_with(with_field("ev", "batteryChemistry", json!("Other")));
    assert_eq!(
        refused(&other),
        ProjectionError::UnmappedChemistry {
            code: "Other".to_owned()
        }
    );

    let solid_state = passport_with(with_field("ev", "batteryChemistry", json!("solid-state")));
    assert_eq!(
        refused(&solid_state),
        ProjectionError::UnmappedChemistry {
            code: "solid-state".to_owned()
        }
    );
}

#[test]
fn a_country_that_has_no_alpha_3_form_is_refused() {
    // `XX` is not an assigned code, and `ZZ` has no entry in the table.
    for code in ["XX", "ZZ"] {
        let data = with_field(
            "ev",
            "manufacturingPlace",
            json!(format!("{code}:Somewhere")),
        );
        assert_eq!(
            refused(&passport_with(data)),
            ProjectionError::UnmappedCountry {
                code: code.to_owned()
            }
        );
    }
}

#[test]
fn a_place_whose_country_is_not_a_code_is_refused() {
    let data = with_field("ev", "manufacturingPlace", json!("Spain:Zaragoza"));
    assert_eq!(
        refused(&passport_with(data)),
        ProjectionError::UnmappedCountry {
            code: "Spain".to_owned()
        }
    );
}

#[test]
fn a_critical_raw_material_with_no_concept_is_refused() {
    let data = with_field(
        "ev",
        "criticalRawMaterials",
        json!([{ "name": "lithium" }, { "name": "unobtanium" }]),
    );
    assert_eq!(
        refused(&passport_with(data)),
        ProjectionError::UnmappedMaterial {
            name: "unobtanium".to_owned()
        }
    );
}

/// A broader name than the concept's is not the concept: plain nickel is not
/// battery-grade nickel, and the model's rare earths are split into a heavy and a
/// light concept. Such a name is refused, not matched to the nearest concept.
#[test]
fn a_name_broader_than_its_concept_is_refused() {
    for name in [
        "nickel",
        "aluminium",
        "bauxite",
        "rare earth elements",
        "silicon",
        "titanium",
        "platinum",
    ] {
        let data = with_field("ev", "criticalRawMaterials", json!([{ "name": name }]));
        assert_eq!(
            refused(&passport_with(data)),
            ProjectionError::UnmappedMaterial {
                name: name.to_owned()
            },
            "{name}"
        );
    }
}

#[test]
fn a_refusal_names_what_it_refused_in_its_message() {
    let message = refused(&passport_with(with_field(
        "ev",
        "batteryChemistry",
        json!("solid-state"),
    )))
    .to_string();
    assert!(message.contains("solid-state"), "{message}");
}

/// The act's level is the one the registry holds a battery to, so a passport that
/// states another is refused rather than projected under a level the act denies.
#[test]
fn a_level_the_act_contradicts_is_refused() {
    for (level, stated) in [(Granularity::Batch, "batch"), (Granularity::Model, "model")] {
        let mut passport = passport("ev");
        passport.granularity = Some(level);
        assert_eq!(
            refused(&passport),
            ProjectionError::GranularityContradictsAct {
                stated,
                fixed: "item"
            }
        );
    }
}

/// The act's level and the passport's, side by side.
#[test]
fn the_act_wins_over_a_level_the_passport_states() {
    assert_eq!(
        settle_granularity(Some(Granularity::Batch), Some(Granularity::Item)),
        Err(ProjectionError::GranularityContradictsAct {
            stated: "batch",
            fixed: "item"
        })
    );
    assert_eq!(
        settle_granularity(Some(Granularity::Item), Some(Granularity::Item)),
        Ok(Some(Granularity::Item))
    );
    assert_eq!(
        settle_granularity(None, Some(Granularity::Item)),
        Ok(Some(Granularity::Item))
    );
}

#[test]
fn a_facility_country_that_is_not_an_assigned_code_is_refused() {
    let mut passport = passport("ev");
    passport.facility = Some(dpp_domain::FacilitySnapshot {
        scheme: "national".into(),
        value: "FAC-001".into(),
        name: "Plant One".into(),
        country: "XX".into(),
        address: None,
        locality: Some("Town".into()),
        region: None,
        identifier: None,
    });
    assert_eq!(
        refused(&passport),
        ProjectionError::UnmappedCountry {
            code: "XX".to_owned()
        }
    );
}
