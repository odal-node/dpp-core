//! The content specifications a passport records: what is refused, and what is kept.

use super::super::*;
use crate::error::dpp::DppError;
use crate::field_error::FieldError;
use crate::test_support::{POINTS_2_AND_3, POINTS_2_AND_4};

use super::common::make_passport;

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/1.0.0";
const BATTERIES: &str = "https://repository.product-passport.ec.europa.eu/product/batteries/1.0.0";
const EVB: &str =
    "https://repository.product-passport.ec.europa.eu/product/batteries/subgroup/evb/1.0.0";

fn refusals(passport: &Passport) -> Vec<FieldError> {
    match passport.validate() {
        Ok(()) => Vec::new(),
        Err(DppError::Validation(errors)) => errors.errors,
        Err(other) => panic!("expected a validation failure, got {other:?}"),
    }
}

fn refused_at(passport: &Passport, field: &str) -> bool {
    refusals(passport).iter().any(|e| e.field == field)
}

#[test]
fn three_absolute_https_iris_are_accepted() {
    let mut p = make_passport();
    p.content_specifications = vec![CORE.into(), BATTERIES.into(), EVB.into()];
    assert_eq!(refusals(&p), Vec::new());
}

#[test]
fn an_http_iri_is_accepted_too() {
    let mut p = make_passport();
    p.content_specifications = vec!["http://specifications.example/core/1.0.0".into()];
    assert_eq!(refusals(&p), Vec::new());
}

#[test]
fn a_relative_iri_is_refused() {
    let mut p = make_passport();
    p.content_specifications = vec![CORE.into(), "core/1.0.0".into()];
    assert!(
        refused_at(&p, "/contentSpecifications/1"),
        "{:?}",
        refusals(&p)
    );
    assert!(!refused_at(&p, "/contentSpecifications/0"));
}

#[test]
fn an_empty_entry_is_refused() {
    let mut p = make_passport();
    p.content_specifications = vec![String::new()];
    assert!(
        refused_at(&p, "/contentSpecifications/0"),
        "{:?}",
        refusals(&p)
    );
}

#[test]
fn an_iri_with_another_scheme_is_refused() {
    let mut p = make_passport();
    p.content_specifications = vec![
        "urn:example:core:1.0.0".into(),
        "ftp://example.com/core".into(),
    ];
    assert!(refused_at(&p, "/contentSpecifications/0"));
    assert!(refused_at(&p, "/contentSpecifications/1"));
}

#[test]
fn a_repeated_entry_is_refused_at_its_second_place() {
    let mut p = make_passport();
    p.content_specifications = vec![CORE.into(), BATTERIES.into(), CORE.into()];
    assert!(
        refused_at(&p, "/contentSpecifications/2"),
        "{:?}",
        refusals(&p)
    );
    assert!(!refused_at(&p, "/contentSpecifications/0"));
}

#[test]
fn the_list_round_trips_in_order_under_its_camel_case_key() {
    let mut p = make_passport();
    p.content_specifications = vec![CORE.into(), BATTERIES.into(), EVB.into()];
    let json = serde_json::to_value(&p).expect("serialises");
    assert_eq!(
        json["contentSpecifications"],
        serde_json::json!([CORE, BATTERIES, EVB])
    );
    let back: Passport = serde_json::from_value(json).expect("reads back");
    assert_eq!(back.content_specifications, p.content_specifications);
}

#[test]
fn an_empty_list_writes_no_key() {
    let p = make_passport();
    let json = serde_json::to_value(&p).expect("serialises");
    assert!(json.get("contentSpecifications").is_none());
}

/// 🚨 The envelope is additive-only: a document written before the field existed
/// must still read, with nothing recorded.
#[test]
fn a_document_written_before_the_field_existed_still_reads() {
    let mut json = serde_json::to_value(make_passport()).expect("serialises");
    json.as_object_mut()
        .expect("an object")
        .remove("contentSpecifications");
    let back: Passport = serde_json::from_value(json).expect("an old document reads");
    assert!(back.content_specifications.is_empty());
}

/// Reading never refuses a value: a stored or fetched document keeps what it
/// says, and only the write-time check judges it.
#[test]
fn reading_keeps_an_entry_that_validation_refuses() {
    let mut json = serde_json::to_value(make_passport()).expect("serialises");
    json["contentSpecifications"] = serde_json::json!(["not an iri"]);
    let back: Passport = serde_json::from_value(json).expect("reads as written");
    assert_eq!(back.content_specifications, vec!["not an iri".to_owned()]);
    assert!(refused_at(&back, "/contentSpecifications/0"));
}

/// The specifications are public with the other envelope identity fields: the table
/// holds no entry for them, so redaction keeps them for every audience, and the
/// signed public view carries them as `schemaVersion` is carried.
#[test]
fn the_public_view_keeps_the_content_specifications() {
    use crate::access::redact_passport;
    use crate::disclosure::DisclosureSet;

    let mut p = make_passport();
    p.content_specifications = vec![CORE.into(), BATTERIES.into(), EVB.into()];
    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4, POINTS_2_AND_3] {
        let view = serde_json::to_value(redact_passport(&p, classes)).expect("serialises");
        assert_eq!(
            view["contentSpecifications"],
            serde_json::json!([CORE, BATTERIES, EVB]),
            "{classes:?}"
        );
        assert!(view.get("schemaVersion").is_some(), "{classes:?}");
    }
}

/// Every repeat is named, and a long list costs time in proportion to its length.
#[test]
fn repeats_in_a_long_list_are_all_named() {
    let mut p = make_passport();
    p.content_specifications = (0..20_000)
        .map(|n| format!("https://specifications.example/{n:06}"))
        .collect();
    assert_eq!(refusals(&p), Vec::new());
    p.content_specifications.extend([CORE; 3].map(String::from));
    let repeated: Vec<String> = refusals(&p).into_iter().map(|e| e.field).collect();
    assert_eq!(
        repeated,
        [
            "/contentSpecifications/20001",
            "/contentSpecifications/20002"
        ]
    );
}
