//! Actor identifiers in a passport must be checked before first publish.

use super::super::super::*;
use crate::facility::FacilitySnapshot;
use crate::identifier::ActorIdentifier;
use crate::operator::{ResponsibilityBasis, ResponsibleOperator, ResponsibleOperatorSnapshot};
use crate::product_group::{FibreEntry, ProductGroup, ProductGroupData};
use crate::status::PassportStatus;

fn textile_draft() -> Passport {
    let mut textile = crate::test_support::sample_textile_data();
    textile.fibre_composition = vec![FibreEntry {
        fibre: "cotton".into(),
        pct: 100.0,
        country_of_origin: None,
    }];
    Passport {
        product_group: ProductGroup::Textile,
        product_group_data: Some(ProductGroupData::Textile(Box::new(textile))),
        schema_version: crate::test_support::current_schema_version("textile"),
        ..crate::test_support::sample_passport()
    }
}

fn unrecognised_identifier() -> ActorIdentifier {
    serde_json::from_value(serde_json::json!({
        "scheme": "did",
        "did": "did:web:example.com"
    }))
    .expect("an unrecognised scheme is read")
}

pub(super) fn wrong_gln() -> ActorIdentifier {
    serde_json::from_value(serde_json::json!({
        "scheme": "gs1",
        "ai": "414",
        "gln": "4012345000008"
    }))
    .expect("a schema-valid GLN with a wrong check digit is readable")
}

#[test]
fn first_publish_refuses_an_unrecognised_facility_identifier() {
    let mut passport = textile_draft();
    passport.facility = Some(FacilitySnapshot {
        scheme: "gln".into(),
        value: "4012345000009".into(),
        name: "Plant".into(),
        country: "DE".into(),
        address: None,
        locality: None,
        region: None,
        identifier: Some(unrecognised_identifier()),
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("an identifier the build cannot validate is not publishable");
    assert!(error.to_string().contains("facility"), "{error}");
}

#[test]
fn first_publish_refuses_a_facility_gln_with_a_wrong_check_digit() {
    let mut passport = textile_draft();
    passport.facility = Some(FacilitySnapshot {
        scheme: "gln".into(),
        value: "4012345000009".into(),
        name: "Plant".into(),
        country: "DE".into(),
        address: None,
        locality: None,
        region: None,
        identifier: Some(wrong_gln()),
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("a wrong check digit cannot be published");
    assert!(
        error.to_string().contains("/facility/identifier"),
        "{error}"
    );
}

#[test]
fn first_publish_refuses_a_legacy_facility_gln_with_a_wrong_check_digit() {
    let mut passport = textile_draft();
    passport.facility = Some(FacilitySnapshot {
        scheme: "gln".into(),
        value: "4012345000008".into(),
        name: "Plant".into(),
        country: "DE".into(),
        address: None,
        locality: None,
        region: None,
        identifier: None,
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("a legacy GLN with a wrong check digit cannot be published");
    assert!(
        error.to_string().contains("/facility/identifier"),
        "{error}"
    );
}

#[test]
fn first_publish_refuses_an_unrecognised_operator_identifier() {
    let mut passport = textile_draft();
    passport.responsible_operator = Some(ResponsibleOperatorSnapshot {
        operator: ResponsibleOperator {
            did: "did:web:example.com".into(),
            name: "Operator".into(),
            role: crate::operator::OperatorRole::Manufacturer,
            eu_operator_id: None,
            eu_operator_id_scheme: None,
            identifier: Some(unrecognised_identifier()),
            country: "DE".into(),
            registered_trade_name: None,
            postal_address: None,
            electronic_address: None,
        },
        basis: ResponsibilityBasis::MarketSurveillanceArt4,
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("an identifier the build cannot validate is not publishable");
    assert!(error.to_string().contains("responsibleOperator"), "{error}");
}

#[test]
fn first_publish_refuses_a_legacy_operator_gln_with_a_wrong_check_digit() {
    let mut passport = textile_draft();
    passport.responsible_operator = Some(ResponsibleOperatorSnapshot {
        operator: ResponsibleOperator {
            did: "did:web:example.com".into(),
            name: "Operator".into(),
            role: crate::operator::OperatorRole::Manufacturer,
            eu_operator_id: Some("4012345000008".into()),
            eu_operator_id_scheme: Some("gln".into()),
            identifier: None,
            country: "DE".into(),
            registered_trade_name: None,
            postal_address: None,
            electronic_address: None,
        },
        basis: ResponsibilityBasis::MarketSurveillanceArt4,
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("a legacy GLN with a wrong check digit cannot be published");
    assert!(
        error
            .to_string()
            .contains("/responsibleOperator/operator/identifier"),
        "{error}"
    );
}

#[test]
fn first_publish_refuses_a_carbon_footprint_plant_with_a_wrong_check_digit() {
    let mut passport =
        super::battery_content::publishable_battery(crate::product_group::BatteryType::Ev);
    let mut declaration = crate::test_support::sample_carbon_footprint_declaration();
    declaration.manufacturing_plant_identifier = Some(wrong_gln());
    if let Some(ProductGroupData::Battery(battery)) = passport.product_group_data.as_mut() {
        battery.carbon_footprint_declaration = Some(declaration);
    }

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("a wrong check digit cannot be published");
    assert!(
        error
            .to_string()
            .contains("/productGroupData/carbonFootprintDeclaration/manufacturingPlantIdentifier"),
        "{error}"
    );
}
