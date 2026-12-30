//! The first publish refuses a compliance determination that is not bound to the
//! `productGroupData` the passport holds, and refuses nothing else about it.

use super::super::Passport;
use crate::compliance::ComplianceResult;
use crate::error::dpp::DppError;
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::status::PassportStatus;
use crate::test_support::{sample_passport, sample_textile_data};

/// A textile the schema accepts, because first publish holds the data to its declared version.
fn valid_textile() -> crate::product_group::TextileData {
    let mut data = sample_textile_data();
    data.fibre_composition = vec![crate::product_group::FibreEntry {
        fibre: "cotton".into(),
        pct: 100.0,
        country_of_origin: None,
    }];
    data
}

/// A textile draft carrying `productGroupData`, so a determination has data to bind to.
fn draft_with_data() -> Passport {
    let mut passport = sample_passport();
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(valid_textile())));
    passport.schema_version = crate::test_support::current_schema_version("textile");
    passport
}

/// Whether a refusal names the compliance determination as the field at fault.
fn refused_on_compliance_result(err: &DppError) -> bool {
    matches!(err, DppError::Validation(errors) if errors.errors.iter().any(|e| e.field == "/complianceResult"))
}

#[test]
fn a_determination_bound_to_its_data_publishes() {
    let mut passport = draft_with_data();
    passport
        .attach_compliance_result(ComplianceResult::default())
        .unwrap();

    passport.transition_to(PassportStatus::Published).unwrap();
    assert_eq!(passport.status, PassportStatus::Published);
}

#[test]
fn a_determination_from_older_data_is_refused_until_reassessed() {
    let mut passport = draft_with_data();
    passport
        .attach_compliance_result(ComplianceResult::default())
        .unwrap();

    let mut edited = valid_textile();
    edited.country_of_origin = "DE".into();
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(edited)));

    let err = passport
        .transition_to(PassportStatus::Published)
        .unwrap_err();
    assert!(refused_on_compliance_result(&err));
    assert_eq!(passport.status, PassportStatus::Draft);

    passport
        .attach_compliance_result(ComplianceResult::default())
        .unwrap();
    passport.transition_to(PassportStatus::Published).unwrap();
    assert_eq!(passport.status, PassportStatus::Published);
}

#[test]
fn a_determination_that_was_never_bound_is_refused() {
    let mut passport = draft_with_data();
    passport.compliance_result = Some(ComplianceResult::default());

    let err = passport
        .transition_to(PassportStatus::Published)
        .unwrap_err();
    assert!(refused_on_compliance_result(&err));
}

#[test]
fn a_determination_for_another_product_group_is_refused() {
    let mut passport = draft_with_data();
    passport
        .attach_compliance_result(ComplianceResult::default())
        .unwrap();

    // The data still states the first group, so the passport is refused for naming two
    // before its determination is looked at.
    passport.product_group = ProductGroup::Electronics;

    let err = passport
        .transition_to(PassportStatus::Published)
        .unwrap_err();
    assert!(err.to_string().contains("/productGroup:"), "{err}");
    assert_eq!(passport.status, PassportStatus::Draft);
}

#[test]
fn republishing_a_suspended_passport_is_not_regated() {
    let mut passport = draft_with_data();
    passport
        .attach_compliance_result(ComplianceResult::default())
        .unwrap();
    passport.transition_to(PassportStatus::Published).unwrap();
    passport.transition_to(PassportStatus::Suspended).unwrap();

    let mut edited = valid_textile();
    edited.country_of_origin = "DE".into();
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(edited)));

    passport.transition_to(PassportStatus::Published).unwrap();
    assert_eq!(passport.status, PassportStatus::Published);
}

#[test]
fn a_passport_with_no_determination_publishes_as_before() {
    let mut passport = draft_with_data();
    assert!(passport.compliance_result.is_none());

    passport.transition_to(PassportStatus::Published).unwrap();
    assert_eq!(passport.status, PassportStatus::Published);
}

#[test]
fn a_compliance_determination_cannot_be_attached_to_unread_data() {
    let mut passport = draft_with_data();
    passport.product_group_data = Some(ProductGroupData::Unread {
        product_group: ProductGroup::Textile,
        payload: serde_json::json!({
            "productGroup": "textile",
            "productIdentifier": { "scheme": "gs1", "gtin": "09506000134351" }
        }),
        reason: "GTIN check digit failed".to_owned(),
    });

    let error = passport
        .attach_compliance_result(ComplianceResult::default())
        .expect_err("unread data cannot receive a compliance determination");
    assert!(error.to_string().contains("not evaluated"), "{error}");
    assert!(passport.compliance_result.is_none());
}
