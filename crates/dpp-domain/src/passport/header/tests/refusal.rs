//! Which passports have no header, and which member the refusal names.

use serde_json::json;

use super::super::{PassportHeader, PassportHeaderError};
use super::common::{SCHEMA, facility, operator, published};
use crate::catalog::Granularity;
use crate::identifier::{ActorIdentifierError, ProductIdentifier};
use crate::passport::Passport;
use crate::product_group::ProductGroupData;
use crate::status::PassportStatus;
use crate::test_support::sample_textile_data;

/// Why `passport` has no header.
fn refusal(passport: &Passport) -> PassportHeaderError {
    PassportHeader::from_passport(passport, SCHEMA).expect_err("the passport has no header")
}

/// Assert that the refusal is a missing `member`, and that its message names it.
fn assert_missing(error: &PassportHeaderError, member: &str) {
    assert!(
        matches!(error, PassportHeaderError::Missing { member: named, .. } if *named == member),
        "{error:?}"
    );
    assert!(
        error.to_string().contains(&format!("`{member}`")),
        "{error}"
    );
}

#[test]
fn a_draft_has_none() {
    let mut passport = published();
    passport.status = PassportStatus::Draft;

    assert_eq!(refusal(&passport), PassportHeaderError::Draft);
}

#[test]
fn a_passport_with_no_responsible_operator_is_refused() {
    let mut passport = published();
    passport.responsible_operator = None;

    assert_missing(&refusal(&passport), "economicOperatorId");
}

/// A DID that an operator names for itself is not an operator identifier under
/// EN 18219 clause 6.4, so it does not stand in for one.
#[test]
fn an_operator_with_only_a_did_is_refused() {
    let mut passport = published();
    passport.responsible_operator = Some(operator(None, None));

    assert_missing(&refusal(&passport), "economicOperatorId");
}

#[test]
fn an_operator_in_a_scheme_with_no_clause_6_route_is_refused() {
    let mut passport = published();
    passport.responsible_operator = Some(operator(Some("vat"), Some("DE123456789")));

    assert_eq!(
        refusal(&passport),
        PassportHeaderError::Identifier {
            member: "economicOperatorId",
            source: ActorIdentifierError::Unmapped {
                scheme: "vat".to_owned()
            },
        }
    );
}

/// Reading a typed identifier checks only its shape, so a bad value can arrive in
/// a stored passport. It is checked again before it is written.
#[test]
fn a_typed_identifier_that_fails_its_scheme_is_refused() {
    let mut passport = published();
    let mut snapshot = operator(None, None);
    snapshot.operator.identifier = Some(
        serde_json::from_value(json!({ "scheme": "icd", "icd": "0199", "value": "NOT-AN-LEI" }))
            .expect("reads"),
    );
    passport.responsible_operator = Some(snapshot);

    let error = refusal(&passport);

    assert!(
        matches!(
            &error,
            PassportHeaderError::Identifier {
                member: "economicOperatorId",
                source: ActorIdentifierError::InvalidValue { .. },
            }
        ),
        "{error:?}"
    );
}

/// An optional member is left out when there is no way to write it, not when what
/// is recorded is wrong.
#[test]
fn a_facility_gln_with_a_wrong_check_digit_is_refused() {
    let mut passport = published();
    passport.facility = Some(facility("gln", "4012345000000"));

    let error = refusal(&passport);

    assert!(
        matches!(
            &error,
            PassportHeaderError::Identifier {
                member: "facilityId",
                ..
            }
        ),
        "{error:?}"
    );
}

#[test]
fn a_gtin_with_no_data_carrier_link_is_refused() {
    for link in [None, Some("  ".to_owned())] {
        let mut passport = published();
        passport.qr_code_url = link;

        assert_missing(&refusal(&passport), "uniqueProductIdentifier");
    }
}

/// The header would state one level and carry an identifier at another, or name another
/// product.
#[test]
fn a_data_carrier_link_that_names_something_else_is_refused() {
    use Granularity::{Batch, Item, Model};

    for (level, link) in [
        (Batch, "https://id.example/01/09506000134352/21/A1"),
        (Model, "https://id.example/01/09506000134352/21/A1"),
        (Model, "https://id.example/01/09506000134352/10/B1"),
        (Item, "https://id.example/01/09506000134352/10/B1"),
        (Item, "https://id.example/01/09506000134352"),
        (Item, "https://id.example/01/09506000134352/21/"),
        (Item, "https://id.example/01/04012345000009/21/A1"),
        (Item, "https://id.example/passport/A1"),
        (Item, "not-a-url/01/09506000134352/21/A1"),
        (Item, "ftp://id.example/01/09506000134352/21/A1"),
        (Item, "https:///01/09506000134352/21/A1"),
        (Item, "https://01/09506000134352/21/A1"),
    ] {
        let mut passport = published();
        passport.granularity = Some(level);
        passport.batch_id = Some("B1".to_owned());
        passport.qr_code_url = Some(link.to_owned());

        let error = refusal(&passport);

        assert!(
            matches!(
                error,
                PassportHeaderError::Contradiction {
                    member: "uniqueProductIdentifier",
                    ..
                }
            ),
            "{level:?} {link}: {error:?}"
        );
    }
}

#[test]
fn a_passport_with_no_product_identifier_is_refused() {
    let mut passport = published();
    passport.product_group_data = None;

    assert_missing(&refusal(&passport), "uniqueProductIdentifier");
}

#[test]
fn a_blank_schema_version_is_refused() {
    let error = PassportHeader::from_passport(&published(), "  ").expect_err("no header");

    assert_missing(&error, "dppSchemaVersion");
}

#[test]
fn a_level_nobody_states_is_refused() {
    let mut passport = published();
    let mut data = sample_textile_data();
    data.product_identifier =
        ProductIdentifier::did("did:web:example.com:product:1").expect("a DID");
    passport.product_group_data = Some(ProductGroupData::Textile(Box::new(data)));
    passport.granularity = None;

    assert_missing(&refusal(&passport), "granularity");
}
