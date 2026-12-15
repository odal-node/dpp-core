//! The manufacturer's web address and e-mail address, read from their own fields, and the
//! electronic address that stands in for them only when neither is stated.

use serde_json::{Value, json};

use super::common::passport;
use crate::semantic::{AccessLevel, project_battery};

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
