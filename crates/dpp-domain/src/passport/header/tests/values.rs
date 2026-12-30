//! What each member of the header is taken from, and how it is written.

use serde_json::{Value, json};

use super::super::{DppStatus, PassportHeader};
use super::common::{CARRIER, LEI, SCHEMA, facility, header, operator, published};
use crate::identifier::{ActorIdentifier, Icd, ProductIdentifier};
use crate::product_group::ProductGroupData;
use crate::status::PassportStatus;
use crate::test_support::sample_textile_data;

#[test]
fn every_member_is_taken_from_the_passport() {
    let written = serde_json::to_value(header(&published())).expect("serialises");

    assert_eq!(
        written,
        json!({
            "digitalProductPassportId": "urn:uuid:0190f3a2-7b1c-7def-8a1b-2c3d4e5f6a7b",
            "uniqueProductIdentifier": CARRIER,
            "granularity": "item",
            "dppSchemaVersion": SCHEMA,
            "dppStatus": "active",
            "lastUpdated": "2026-03-04T05:06:07Z",
            "economicOperatorId": format!("0199:{LEI}"),
            "facilityId": "(414)4012345000009",
            "contentSpecificationIds": ["https://example.com/spec/1.0.0"],
        })
    );
}

#[test]
fn the_listed_members_are_the_ones_written() {
    let written = serde_json::to_value(header(&published())).expect("serialises");
    let mut keys: Vec<&str> = written
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut listed = PassportHeader::MEMBERS.to_vec();
    keys.sort_unstable();
    listed.sort_unstable();

    assert_eq!(keys, listed);
}

#[test]
fn an_optional_member_the_passport_does_not_record_is_absent() {
    let mut passport = published();
    passport.facility = None;
    passport.content_specifications.clear();

    let written = serde_json::to_value(header(&passport)).expect("serialises");

    assert_eq!(written.get("facilityId"), None::<&Value>);
    assert_eq!(written.get("contentSpecificationIds"), None::<&Value>);
}

#[test]
fn a_facility_in_a_scheme_with_no_clause_6_route_is_left_out() {
    let mut passport = published();
    passport.facility = Some(facility("national", "FAC-001"));

    assert_eq!(header(&passport).facility_id, None);
}

#[test]
fn an_operator_named_by_a_gln_is_written_with_the_party_ai() {
    let mut passport = published();
    passport.responsible_operator = Some(operator(Some("gln"), Some("9506000134352")));

    assert_eq!(header(&passport).economic_operator_id, "(417)9506000134352");
}

#[test]
fn a_typed_identifier_is_written_with_its_icd() {
    let mut passport = published();
    let mut snapshot = operator(None, None);
    snapshot.operator.identifier =
        Some(ActorIdentifier::iso6523(Icd::duns(), "150483782").expect("nine digits"));
    passport.responsible_operator = Some(snapshot);

    assert_eq!(header(&passport).economic_operator_id, "0060:150483782");
}

#[test]
fn an_identification_link_and_a_did_are_written_as_they_are() {
    for (identifier, expected) in [
        (
            ProductIdentifier::identification_link("https://example.com/p/1").expect("a URL"),
            "https://example.com/p/1",
        ),
        (
            ProductIdentifier::did("did:web:example.com:product:1").expect("a DID"),
            "did:web:example.com:product:1",
        ),
    ] {
        let mut passport = published();
        let mut data = sample_textile_data();
        data.product_identifier = identifier;
        passport.product_group_data = Some(ProductGroupData::Textile(Box::new(data)));

        assert_eq!(header(&passport).unique_product_identifier, expected);
    }
}

#[test]
fn each_state_but_draft_reads_as_one_status() {
    let table = [
        (PassportStatus::Published, DppStatus::Active),
        (PassportStatus::Suspended, DppStatus::Inactive),
        (PassportStatus::Deactivated, DppStatus::Inactive),
        (PassportStatus::Retired, DppStatus::Archived),
        (PassportStatus::Superseded, DppStatus::Archived),
    ];
    assert_eq!(table.len() + 1, PassportStatus::ALL.len());

    for (status, expected) in table {
        let mut passport = published();
        passport.status = status.clone();

        assert_eq!(header(&passport).dpp_status, expected, "{status}");
    }
}
