//! What `ManufacturerInfo::country` accepts, what the Art. 27(6) contact fields
//! carry, and what a document written before any of them existed does.

use super::super::ManufacturerInfo;

fn manufacturer(country: Option<&str>) -> ManufacturerInfo {
    ManufacturerInfo {
        name: "Example Batteries GmbH".to_owned(),
        address: "Alexanderplatz 1, Berlin".to_owned(),
        country: country.map(str::to_owned),
        did_web_url: None,
        registered_trade_mark: None,
        identifier: None,
        registered_trade_name: None,
        electronic_address: None,
        website: None,
        email: None,
        telephone: None,
    }
}

/// The envelope is additive-only and has no lens, so this is the property that
/// matters most: a passport stored before the field existed must still read.
#[test]
fn a_document_written_before_the_field_existed_reads_with_no_country() {
    let stored = serde_json::json!({
        "name": "Example Batteries GmbH",
        "address": "Alexanderplatz 1, Berlin",
        "didWebUrl": null,
    });
    let info: ManufacturerInfo = serde_json::from_value(stored).expect("pre-field document reads");
    assert_eq!(info.country, None);
    assert_eq!(info.name, "Example Batteries GmbH");
}

#[test]
fn the_wire_key_is_country() {
    let json = serde_json::to_value(manufacturer(Some("DE"))).unwrap();
    assert_eq!(json["country"], "DE");
}

#[test]
fn an_assigned_code_is_accepted() {
    assert!(manufacturer(Some("DE")).validate_country().is_ok());
    assert!(manufacturer(Some("BD")).validate_country().is_ok());
}

/// An unstated country is not an invalid one. Rejecting `None` would make the
/// field required, which the envelope's additive-only rule forbids.
#[test]
fn an_absent_country_is_not_an_error() {
    assert!(manufacturer(None).validate_country().is_ok());
}

/// The check is membership in the assigned ISO 3166-1 set, not two uppercase
/// letters. `XX` is the case that separates the two, and it is the one a
/// shape-only check lets through.
#[test]
fn a_well_formed_but_unassigned_code_is_refused() {
    assert_eq!(manufacturer(Some("XX")).validate_country(), Err("XX"));
    assert_eq!(manufacturer(Some("QZ")).validate_country(), Err("QZ"));
}

/// The failure mode this field exists to end: a country written into the
/// address, or an address written into the country.
#[test]
fn a_country_name_or_an_address_is_refused_where_a_code_belongs() {
    assert_eq!(
        manufacturer(Some("Germany")).validate_country(),
        Err("Germany")
    );
    assert_eq!(manufacturer(Some("de")).validate_country(), Err("de"));
    assert_eq!(
        manufacturer(Some("Alexanderplatz 1, Berlin")).validate_country(),
        Err("Alexanderplatz 1, Berlin")
    );
}

// ── ESPR Art. 27(6) contact details ──────────────────────────────────────────

/// The same additive property as the country test, for the two fields added
/// for Art. 27(6). A pre-field document is the common case, not an edge one:
/// every passport written before this release is one.
#[test]
fn a_document_written_before_the_contact_fields_existed_reads_with_neither() {
    let stored = serde_json::json!({
        "name": "Example Batteries GmbH",
        "address": "Alexanderplatz 1, Berlin",
        "country": "DE",
    });
    let info: ManufacturerInfo = serde_json::from_value(stored).expect("pre-field document reads");
    assert_eq!(info.registered_trade_name, None);
    assert_eq!(info.electronic_address, None);
}

/// Art. 27(6) names the legal name and the trade name as alternatives precisely
/// because they differ, so the test uses two that do. A round-trip through one
/// `name` field could not tell them apart, which is the defect this closes.
#[test]
fn a_trade_name_distinct_from_the_legal_name_round_trips() {
    let mut info = manufacturer(Some("DE"));
    info.registered_trade_name = Some("Example Batteries".to_owned());
    info.electronic_address = Some("contact@batteries.example".to_owned());

    let json = serde_json::to_value(&info).expect("serialises");
    assert_eq!(json["name"], "Example Batteries GmbH");
    assert_eq!(json["registeredTradeName"], "Example Batteries");
    assert_eq!(json["electronicAddress"], "contact@batteries.example");

    let back: ManufacturerInfo = serde_json::from_value(json).expect("deserialises");
    assert_eq!(
        back.registered_trade_name.as_deref(),
        Some("Example Batteries")
    );
    assert_eq!(
        back.electronic_address.as_deref(),
        Some("contact@batteries.example")
    );
}

/// An absent field is omitted rather than serialised as `null`, matching every
/// other optional envelope field and keeping a stored document from gaining
/// two null keys it never had.
#[test]
fn unstated_contact_fields_are_omitted_not_nulled() {
    let json = serde_json::to_value(manufacturer(Some("DE"))).expect("serialises");
    assert!(
        json.get("registeredTradeName").is_none(),
        "expected the key to be absent, got {json}"
    );
    assert!(json.get("electronicAddress").is_none());
}

/// Art. 27(6)(a) puts the contact details on the **public part** of the
/// passport specifically, so they must survive redaction to the anonymous
/// audience. `manufacturer` carries no disclosure entry and therefore defaults
/// to `Public` — this pins that default rather than leaving it to be discovered
/// later by someone classifying the nested keys "for safety".
#[test]
fn the_public_view_keeps_the_contact_details() {
    use crate::access::redact_passport;
    use crate::disclosure::DisclosureSet;

    let mut passport = crate::test_support::fully_populated_passport();
    passport.manufacturer.registered_trade_name = Some("Example Batteries".to_owned());
    passport.manufacturer.electronic_address = Some("contact@batteries.example".to_owned());

    let public = redact_passport(&passport, DisclosureSet::PUBLIC);
    let json = serde_json::to_value(&public).expect("serialises");

    assert_eq!(
        json["manufacturer"]["registeredTradeName"],
        "Example Batteries"
    );
    assert_eq!(
        json["manufacturer"]["electronicAddress"],
        "contact@batteries.example"
    );
}

/// Art. 38(7) of Regulation (EU) 2023/1542 offers the registered trade name and the
/// registered trade mark as alternatives, so the two must be able to differ.
#[test]
fn a_trade_mark_distinct_from_the_trade_name_round_trips() {
    let mut info = manufacturer(Some("DE"));
    info.registered_trade_name = Some("Example Batteries".to_owned());
    info.registered_trade_mark = Some("EXAMPLE CELL".to_owned());

    let json = serde_json::to_value(&info).expect("serialises");
    assert_eq!(json["registeredTradeName"], "Example Batteries");
    assert_eq!(json["registeredTradeMark"], "EXAMPLE CELL");

    let back: ManufacturerInfo = serde_json::from_value(json).expect("deserialises");
    assert_eq!(back.registered_trade_mark.as_deref(), Some("EXAMPLE CELL"));
    assert_eq!(
        back.registered_trade_name.as_deref(),
        Some("Example Batteries")
    );
}

/// The manufacturer's identifier is the operator's type, so it writes the form the
/// operator's does and reads it back as the same identifier.
#[test]
fn a_manufacturer_identifier_round_trips_as_the_operators_does() {
    use crate::identifier::{ActorIdentifier, Icd};

    let lei = ActorIdentifier::iso6523(Icd::lei(), "529900T8BM49AURSDO55").expect("an LEI");
    let mut info = manufacturer(Some("DE"));
    info.identifier = Some(lei.clone());

    let json = serde_json::to_value(&info).expect("serialises");
    assert_eq!(
        json["identifier"],
        serde_json::to_value(&lei).expect("an identifier serialises")
    );

    let back: ManufacturerInfo = serde_json::from_value(json).expect("deserialises");
    assert_eq!(back.identifier, Some(lei));
}

/// A document written before either field existed, with no key for them, must
/// still read, and an unstated field is omitted rather than written as `null`.
#[test]
fn a_document_written_before_the_mark_and_the_identifier_reads_with_neither() {
    let stored = serde_json::json!({
        "name": "Example Batteries GmbH",
        "address": "Alexanderplatz 1, Berlin",
        "country": "DE",
        "registeredTradeName": "Example Batteries",
    });
    let info: ManufacturerInfo = serde_json::from_value(stored).expect("an old document reads");
    assert_eq!(info.registered_trade_mark, None);
    assert_eq!(info.identifier, None);

    let json = serde_json::to_value(&info).expect("serialises");
    assert!(json.get("registeredTradeMark").is_none(), "{json}");
    assert!(json.get("identifier").is_none(), "{json}");
}

/// Both are public with the rest of the manufacturer block, which is what
/// Art. 38(7) and the identifying role of the identifier call for.
#[test]
fn the_public_view_keeps_the_trade_mark_and_the_identifier() {
    use crate::access::redact_passport;
    use crate::disclosure::DisclosureSet;

    let passport = crate::test_support::fully_populated_passport();
    let public = redact_passport(&passport, DisclosureSet::PUBLIC);
    let json = serde_json::to_value(&public).expect("serialises");

    assert_eq!(
        json["manufacturer"]["registeredTradeMark"],
        "EXAMPLE BATTERIES"
    );
    assert!(
        json["manufacturer"]["identifier"].is_object(),
        "the identifier is in the public view: {json}"
    );
}

// ── Web address, e-mail address and telephone ────────────────────────────────

/// The three contact fields sit beside `electronic_address` and do not replace
/// it, so a record can carry all four and each reads back as written.
#[test]
fn a_website_an_email_and_a_telephone_round_trip_beside_the_electronic_address() {
    let mut info = manufacturer(Some("DE"));
    info.electronic_address = Some("https://batteries.example/contact".to_owned());
    info.website = Some("https://batteries.example".to_owned());
    info.email = Some("info@batteries.example".to_owned());
    info.telephone = Some("+49 30 1234567".to_owned());

    let json = serde_json::to_value(&info).expect("serialises");
    assert_eq!(
        json["electronicAddress"],
        "https://batteries.example/contact"
    );
    assert_eq!(json["website"], "https://batteries.example");
    assert_eq!(json["email"], "info@batteries.example");
    assert_eq!(json["telephone"], "+49 30 1234567");

    let back: ManufacturerInfo = serde_json::from_value(json).expect("deserialises");
    assert_eq!(
        back.electronic_address.as_deref(),
        Some("https://batteries.example/contact")
    );
    assert_eq!(back.website.as_deref(), Some("https://batteries.example"));
    assert_eq!(back.email.as_deref(), Some("info@batteries.example"));
    assert_eq!(back.telephone.as_deref(), Some("+49 30 1234567"));
}

/// A document written before the three fields existed has no key for them. It
/// must still read, and an unstated field is omitted rather than written as `null`.
#[test]
fn a_document_written_before_the_web_email_and_telephone_reads_with_none_of_them() {
    let stored = serde_json::json!({
        "name": "Example Batteries GmbH",
        "address": "Alexanderplatz 1, Berlin",
        "country": "DE",
        "electronicAddress": "contact@batteries.example",
    });
    let info: ManufacturerInfo = serde_json::from_value(stored).expect("an old document reads");
    assert_eq!(info.website, None);
    assert_eq!(info.email, None);
    assert_eq!(info.telephone, None);
    assert_eq!(
        info.electronic_address.as_deref(),
        Some("contact@batteries.example")
    );

    let json = serde_json::to_value(&info).expect("serialises");
    for key in ["website", "email", "telephone"] {
        assert!(json.get(key).is_none(), "{key} was written: {json}");
    }
}

/// All three are public with the rest of the manufacturer block: Art. 38(7) has
/// them indicated on the battery, and Annex VI Part A(b) puts them in the passport.
#[test]
fn the_public_view_keeps_the_website_the_email_and_the_telephone() {
    use crate::access::redact_passport;
    use crate::disclosure::DisclosureSet;

    let passport = crate::test_support::fully_populated_passport();
    let public = redact_passport(&passport, DisclosureSet::PUBLIC);
    let json = serde_json::to_value(&public).expect("serialises");

    assert_eq!(json["manufacturer"]["website"], "https://batteries.example");
    assert_eq!(json["manufacturer"]["email"], "info@batteries.example");
    assert_eq!(json["manufacturer"]["telephone"], "+49 30 1234567");
}
