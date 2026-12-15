//! The manufacturing place: read from the facility's own town and region, with the
//! battery's place text as the fallback.

use dpp_domain::FacilitySnapshot;
use serde_json::{Value, json};

use super::common::passport;
use crate::semantic::{AccessLevel, BatteryProjection, project_battery};

fn project(passport: &dpp_domain::Passport) -> BatteryProjection {
    project_battery(passport).expect("the battery projects")
}

fn element<'a>(projection: &'a BatteryProjection, level: AccessLevel, key: &str) -> &'a Value {
    projection.documents[&level]
        .as_object()
        .and_then(|document| document.get(key))
        .unwrap_or_else(|| panic!("`{key}` is missing from the {} document", level.key()))
}

/// A facility of `country`, with the given town and region.
fn facility(country: &str, locality: Option<&str>, region: Option<&str>) -> FacilitySnapshot {
    FacilitySnapshot {
        scheme: "national".into(),
        value: "FAC-001".into(),
        name: "Plant One".into(),
        country: country.into(),
        address: Some("1 Plant Road".into()),
        locality: locality.map(Into::into),
        region: region.map(Into::into),
        identifier: None,
    }
}

fn is_listed(projection: &BatteryProjection, element: &str) -> bool {
    projection
        .omitted
        .iter()
        .any(|o| o.level == AccessLevel::Pub && o.element == element)
}

/// The facility's structured place wins over the battery's free text, and its
/// country is the alpha-3 form of the facility's alpha-2 code.
#[test]
fn the_manufacturing_place_is_the_facilitys_when_it_states_a_town_and_a_region() {
    let mut passport = passport("ev");
    // The text says ES:Zaragoza; the facility says otherwise, and the facility wins.
    passport.facility = Some(facility("DE", Some("Berlin"), Some("Brandenburg")));
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({
            "manufacturingCountry": "DEU",
            "manufacturingCity": "Berlin",
            "manufacturingRegion": "Brandenburg",
        })
    );
    assert!(!is_listed(
        &projection,
        "manufacturingPlace.manufacturingRegion"
    ));
}

#[test]
fn a_facility_with_a_town_and_no_region_lists_the_region_as_omitted() {
    let mut passport = passport("ev");
    passport.facility = Some(facility("FR", Some("Lyon"), None));
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "FRA", "manufacturingCity": "Lyon" })
    );
    assert!(is_listed(
        &projection,
        "manufacturingPlace.manufacturingRegion"
    ));
}

#[test]
fn a_facility_with_a_region_and_no_town_states_the_region_alone() {
    let mut passport = passport("ev");
    passport.facility = Some(facility("IT", None, Some("Lombardy")));
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "ITA", "manufacturingRegion": "Lombardy" })
    );
}

/// A blank town or region is not stated, so a facility holding only blanks does not
/// take the place from the text.
#[test]
fn a_blank_locality_and_region_do_not_count_as_a_place() {
    let mut passport = passport("ev");
    passport.facility = Some(facility("DE", Some("  "), Some("")));
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "ESP", "manufacturingCity": "Zaragoza" }),
        "the facility states no town or region, so the text still gives the place"
    );
}

/// A facility with a country and nothing finer is not a place the model accepts, so
/// the place text, which documents written before the facility fields hold, is read.
#[test]
fn a_facility_with_only_a_country_leaves_the_place_to_the_text() {
    let mut passport = passport("ev");
    passport.facility = Some(facility("DE", None, None));
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "ESP", "manufacturingCity": "Zaragoza" })
    );
}

#[test]
fn without_a_facility_the_text_is_still_read_and_no_region_is_invented() {
    let mut passport = passport("ev");
    passport.facility = None;
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "ESP", "manufacturingCity": "Zaragoza" })
    );
    assert!(is_listed(
        &projection,
        "manufacturingPlace.manufacturingRegion"
    ));
}

/// The facility's country is converted by the table the text path uses, in the
/// same way for every assigned code, and its case is read as the code it spells.
#[test]
fn the_facilitys_country_is_converted_to_alpha_3() {
    for (alpha2, alpha3) in [("ES", "ESP"), ("de", "DEU"), ("BD", "BGD"), ("GB", "GBR")] {
        let mut passport = passport("ev");
        passport.facility = Some(facility(alpha2, Some("Town"), None));
        let projection = project(&passport);
        assert_eq!(
            element(&projection, AccessLevel::Pub, "manufacturingPlace")["manufacturingCountry"],
            json!(alpha3),
            "{alpha2}"
        );
    }
}
