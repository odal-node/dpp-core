//! The scheme of a manufacturer's website is read in any letter case, and the
//! scheme of an identifier is not.

use super::super::*;
use crate::error::dpp::DppError;

use super::common::make_passport;

/// The JSON pointers `validate` reports, one per failed field.
fn validation_fields(passport: &Passport) -> Vec<String> {
    match passport.validate() {
        Ok(()) => Vec::new(),
        Err(DppError::Validation(errors)) => errors.errors.into_iter().map(|e| e.field).collect(),
        Err(other) => panic!("expected a validation failure, got {other:?}"),
    }
}

/// RFC 3986 section 3.1: a scheme is read in any letter case, and a website is
/// a locator that is followed, never compared. It is stored as it was written.
#[test]
fn validate_accepts_a_website_whose_scheme_is_in_any_letter_case() {
    for website in ["HTTPS://example.com", "Http://example.com/contact"] {
        let mut passport = make_passport();
        passport.manufacturer.website = Some(website.to_owned());
        assert_eq!(
            validation_fields(&passport),
            Vec::<String>::new(),
            "{website}"
        );
        assert_eq!(passport.manufacturer.website.as_deref(), Some(website));
    }
}

/// An identifier is compared as a string against the Commission's lower-case
/// IRIs, so the same upper-case scheme is still refused there.
#[test]
fn validate_still_refuses_a_content_specification_with_an_upper_case_scheme() {
    let mut passport = make_passport();
    passport.content_specifications = vec!["HTTPS://repository.example.eu/spec".to_owned()];
    assert_eq!(validation_fields(&passport), ["/contentSpecifications/0"]);
}
