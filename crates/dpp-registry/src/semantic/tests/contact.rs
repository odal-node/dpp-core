//! The manufacturer's web address and e-mail address, read from their own fields, and the
//! electronic address that stands in for them only when neither is stated.

use serde_json::{Value, json};

use super::common::passport;
use super::omission::{is_listed, omitted};
use crate::semantic::{AccessLevel, BatteryProjection, project_battery};

const WEBSITE: &str = "manufacturerContactDetails.manufacturerWebsite";
const EMAIL: &str = "manufacturerContactDetails.manufacturerEmail";

/// The sample passport's electronic address is an e-mail, so a test that sets
/// the explicit fields can tell whether the address leaked into the result.
fn contact_of(passport: &dpp_domain::Passport) -> Option<Value> {
    let projection = project_battery(passport).expect("the battery projects");
    projection.documents[&AccessLevel::Pub]
        .as_object()
        .and_then(|document| document.get("manufacturerContactDetails"))
        .cloned()
}

#[test]
fn an_explicit_website_and_email_are_emitted_together() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = None;
    passport.manufacturer.website = Some("https://example.com".into());
    passport.manufacturer.email = Some("sales@example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({
            "manufacturerWebsite": "https://example.com",
            "manufacturerEmail": "mailto:sales@example.com",
        }))
    );
}

#[test]
fn only_the_explicit_field_that_is_stated_is_emitted() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = None;
    passport.manufacturer.website = Some("https://example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerWebsite": "https://example.com" }))
    );

    passport.manufacturer.website = None;
    passport.manufacturer.email = Some("sales@example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerEmail": "mailto:sales@example.com" }))
    );
}

/// A document written before the explicit fields existed states only the
/// electronic address, and it projects as it did.
#[test]
fn the_electronic_address_is_classified_when_neither_explicit_field_is_stated() {
    let mut passport = passport("ev");
    passport.manufacturer.website = None;
    passport.manufacturer.email = None;
    passport.manufacturer.electronic_address = Some("https://example.com/contact".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerWebsite": "https://example.com/contact" }))
    );

    passport.manufacturer.electronic_address = Some("info@example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerEmail": "mailto:info@example.com" }))
    );

    // A blank explicit field is not stated, so the fallback still applies.
    passport.manufacturer.website = Some("  ".into());
    passport.manufacturer.email = Some(String::new());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerEmail": "mailto:info@example.com" }))
    );
}

/// Where either explicit field is stated, the electronic address is not read:
/// it contributes neither the other member nor a second value for the same one.
#[test]
fn an_explicit_field_takes_precedence_over_the_electronic_address() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = Some("info@example.com".into());
    passport.manufacturer.website = Some("https://example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerWebsite": "https://example.com" }))
    );

    passport.manufacturer.website = None;
    passport.manufacturer.electronic_address = Some("https://example.com/contact".into());
    passport.manufacturer.email = Some("sales@example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({ "manufacturerEmail": "mailto:sales@example.com" }))
    );

    passport.manufacturer.website = Some("https://example.com".into());
    passport.manufacturer.electronic_address = Some("other@example.com".into());
    assert_eq!(
        contact_of(&passport),
        Some(json!({
            "manufacturerWebsite": "https://example.com",
            "manufacturerEmail": "mailto:sales@example.com",
        }))
    );
}

/// The Commission's model has no telephone element, so the number is not emitted.
#[test]
fn the_telephone_is_not_projected() {
    let mut passport = passport("ev");
    passport.manufacturer.telephone = Some("+34 976 000000".into());
    let projection = project_battery(&passport).expect("the battery projects");
    for (level, document) in &projection.documents {
        assert!(
            !document.to_string().contains("34 976"),
            "the {} document carries the number: {document}",
            level.key()
        );
    }
}

/// Project the passport, and check that each contact member is listed as omitted exactly
/// when the emitted contact does not carry it.
fn project_contact(passport: &dpp_domain::Passport) -> BatteryProjection {
    let projection = project_battery(passport).expect("the battery projects");
    let contact = projection.documents[&AccessLevel::Pub]
        .as_object()
        .and_then(|document| document.get("manufacturerContactDetails"));
    for (member, element) in [
        ("manufacturerWebsite", WEBSITE),
        ("manufacturerEmail", EMAIL),
    ] {
        let emitted = contact.is_some_and(|contact| contact.get(member).is_some());
        assert_eq!(
            is_listed(&projection, AccessLevel::Pub, element),
            !emitted,
            "`{element}` is listed as omitted exactly when the contact does not carry it"
        );
    }
    projection
}

#[test]
fn an_absent_e_mail_is_listed_when_only_the_website_is_stated() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = None;
    passport.manufacturer.website = Some("https://example.com".into());
    let projection = project_contact(&passport);
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, EMAIL).reason,
        "no e-mail address is recorded"
    );
}

#[test]
fn an_absent_website_is_listed_when_only_the_e_mail_is_stated() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = None;
    passport.manufacturer.email = Some("sales@example.com".into());
    let projection = project_contact(&passport);
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, WEBSITE).reason,
        "no website is recorded"
    );
}

#[test]
fn no_contact_member_is_listed_when_both_are_stated() {
    let mut passport = passport("ev");
    passport.manufacturer.website = Some("https://example.com".into());
    passport.manufacturer.email = Some("sales@example.com".into());
    let projection = project_contact(&passport);
    assert!(!is_listed(&projection, AccessLevel::Pub, WEBSITE));
    assert!(!is_listed(&projection, AccessLevel::Pub, EMAIL));
}

#[test]
fn the_e_mail_is_listed_when_the_electronic_address_is_a_web_address() {
    let mut passport = passport("ev");
    passport.manufacturer.website = None;
    passport.manufacturer.email = None;
    passport.manufacturer.electronic_address = Some("https://example.com/contact".into());
    let projection = project_contact(&passport);
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, EMAIL).reason,
        "no e-mail address is recorded, and the electronic address is not an e-mail address"
    );
}

#[test]
fn the_website_is_listed_when_the_electronic_address_is_an_e_mail_address() {
    let mut passport = passport("ev");
    passport.manufacturer.website = None;
    passport.manufacturer.email = None;
    passport.manufacturer.electronic_address = Some("info@example.com".into());
    let projection = project_contact(&passport);
    assert_eq!(
        omitted(&projection, AccessLevel::Pub, WEBSITE).reason,
        "no website is recorded, and the electronic address is not a web address"
    );
}

#[test]
fn both_members_are_listed_when_nothing_usable_is_recorded() {
    for electronic_address in [None, Some("the front desk".to_owned())] {
        let mut passport = passport("ev");
        passport.manufacturer.website = None;
        passport.manufacturer.email = None;
        passport.manufacturer.electronic_address = electronic_address;
        let projection = project_contact(&passport);
        assert!(is_listed(
            &projection,
            AccessLevel::Pub,
            "manufacturerContactDetails"
        ));
        assert_eq!(
            omitted(&projection, AccessLevel::Pub, WEBSITE).reason,
            "no website is recorded, and the electronic address is not a web address"
        );
        assert_eq!(
            omitted(&projection, AccessLevel::Pub, EMAIL).reason,
            "no e-mail address is recorded, and the electronic address is not an e-mail address"
        );
    }
}

/// 🚨 In a `mailto:` URI a `#` starts a fragment and a `?` starts the header
/// fields, so an unencoded `sales#team@example.com` names the mailbox `sales`.
/// RFC 6068 section 2 has every other octet percent-encoded.
const ENCODED: [(&str, &str); 9] = [
    ("sales#team@example.com", "mailto:sales%23team@example.com"),
    ("a?b@example.com", "mailto:a%3Fb@example.com"),
    ("100%@example.com", "mailto:100%25@example.com"),
    ("info@example.com", "mailto:info@example.com"),
    ("o'neil+tag@example.com", "mailto:o'neil+tag@example.com"),
    ("jörg@example.com", "mailto:j%C3%B6rg@example.com"),
    // Already a `mailto:` URI: left as it is, never encoded twice.
    ("mailto:x%23y@example.com", "mailto:x%23y@example.com"),
    // A URI scheme is case-insensitive (RFC 3986 section 3.1): still formed.
    ("MAILTO:info@example.com", "MAILTO:info@example.com"),
    ("Mailto:info@example.com", "Mailto:info@example.com"),
];

#[test]
fn the_explicit_email_is_percent_encoded_into_the_mailto_uri() {
    for (address, uri) in ENCODED {
        let mut passport = passport("ev");
        passport.manufacturer.electronic_address = None;
        passport.manufacturer.website = None;
        passport.manufacturer.email = Some(address.into());
        assert_eq!(
            contact_of(&passport),
            Some(json!({ "manufacturerEmail": uri })),
            "{address:?}"
        );
    }
}

#[test]
fn the_electronic_address_fallback_is_percent_encoded_too() {
    for (address, uri) in ENCODED {
        let mut passport = passport("ev");
        passport.manufacturer.website = None;
        passport.manufacturer.email = None;
        passport.manufacturer.electronic_address = Some(address.into());
        assert_eq!(
            contact_of(&passport),
            Some(json!({ "manufacturerEmail": uri })),
            "{address:?}"
        );
    }
}

/// A URI scheme is case-insensitive (RFC 3986 section 3.1), so the fallback reads
/// `HTTPS://` as a web address and `MAILTO:` as an e-mail address, and emits the value
/// as stated, with the scheme in the case it was written.
#[test]
fn the_electronic_address_is_classified_whatever_the_case_of_its_scheme() {
    for (address, member) in [
        ("HTTPS://example.com/contact", "manufacturerWebsite"),
        ("Http://example.com", "manufacturerWebsite"),
        ("MAILTO:info@example.com", "manufacturerEmail"),
    ] {
        let mut passport = passport("ev");
        passport.manufacturer.website = None;
        passport.manufacturer.email = None;
        passport.manufacturer.electronic_address = Some(format!("  {address}  "));
        assert_eq!(
            contact_of(&passport),
            Some(json!({ member: address })),
            "{address:?}"
        );
    }
}
