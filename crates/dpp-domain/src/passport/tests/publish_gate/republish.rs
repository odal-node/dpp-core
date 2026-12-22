//! A republish from `Suspended` checks what this build can read now, and not the content requirements.

use super::super::super::*;
use super::actor_identifiers::wrong_gln;
use super::battery_content::{battery_field, publishable_battery};
use crate::facility::FacilitySnapshot;
use crate::identifier::ActorIdentifier;
use crate::product_group::{BatteryType, ProductGroup, ProductGroupData};
use crate::status::PassportStatus;

/// A battery that was published, then suspended, with the publication timestamp it kept.
fn suspended_battery() -> Passport {
    let mut passport = publishable_battery(BatteryType::Ev);
    passport.status = PassportStatus::Suspended;
    passport.published_at = Some(chrono::Utc::now());
    passport
}

fn facility_with(identifier: ActorIdentifier) -> FacilitySnapshot {
    FacilitySnapshot {
        scheme: "gln".into(),
        value: "4012345000009".into(),
        name: "Plant".into(),
        country: "DE".into(),
        address: None,
        locality: None,
        region: None,
        identifier: Some(identifier),
    }
}

#[test]
fn a_republish_refuses_an_actor_identifier_that_fails_its_check_digit() {
    let mut passport = suspended_battery();
    passport.facility = Some(facility_with(wrong_gln()));

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("an unverified actor identifier cannot be republished");
    assert!(
        error.to_string().contains("/facility/identifier"),
        "{error}"
    );
    assert_eq!(passport.status, PassportStatus::Suspended);
}

#[test]
fn a_republish_refuses_product_group_data_this_build_cannot_read() {
    let mut passport = suspended_battery();
    passport.product_group_data = Some(ProductGroupData::Unread {
        product_group: ProductGroup::Battery,
        payload: serde_json::json!({ "productGroup": "battery" }),
        reason: "the typed model refuses this payload".to_owned(),
    });

    let error = passport
        .transition_to(PassportStatus::Published)
        .expect_err("data that cannot be evaluated cannot be republished");
    assert!(error.to_string().contains("not evaluated"), "{error}");
    assert_eq!(passport.status, PassportStatus::Suspended);
}

#[test]
fn a_republish_does_not_run_the_content_requirements_again() {
    // The same content gap refuses a first publish, so the requirement is real.
    let mut first = publishable_battery(BatteryType::Ev);
    battery_field(&mut first, |b| b.separate_collection_symbol_applied = None);
    first
        .transition_to(PassportStatus::Published)
        .expect_err("a first publish judges the content");

    // A passport published under an earlier table is not stranded by a later one.
    let mut republished = suspended_battery();
    battery_field(&mut republished, |b| {
        b.separate_collection_symbol_applied = None;
    });
    republished
        .transition_to(PassportStatus::Published)
        .expect("a republish judges only what this build can read");
    assert_eq!(republished.status, PassportStatus::Published);
}
