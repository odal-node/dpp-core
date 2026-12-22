//! The rendered text of the registry's error types, pinned.
//!
//! Callers show these messages to people and log them, so each variant's text is
//! written out here in full, and an error that carries no cause says so.

use std::error::Error;

use chrono::{TimeZone, Utc};

use super::super::*;

/// Every variant of [`RegistryValidationError`] with the text it renders.
fn validation_cases() -> Vec<(RegistryValidationError, &'static str)> {
    vec![
        (
            RegistryValidationError::InvalidGtin {
                value: "123".into(),
                reason: "wrong length".into(),
            },
            "invalid GTIN '123': wrong length",
        ),
        (
            RegistryValidationError::InvalidGln {
                value: "456".into(),
                reason: "failed mod-10".into(),
            },
            "invalid GLN '456': failed mod-10",
        ),
        (
            RegistryValidationError::InvalidOperatorId {
                scheme: "lei".into(),
                value: "X1".into(),
            },
            "invalid lei operator identifier 'X1'",
        ),
        (
            RegistryValidationError::InvalidFacilityId {
                scheme: "duns".into(),
                value: "X2".into(),
            },
            "invalid duns facility identifier 'X2'",
        ),
        (
            RegistryValidationError::NoClause6Route {
                subject: "operator",
                scheme: "eori".into(),
            },
            "the operator identifier scheme 'eori' has no EN 18219 clause 6 route in this build: \
             a registration carries an LEI, a D-U-N-S number or a GLN",
        ),
        (
            RegistryValidationError::InvalidCountryCode { code: "xx".into() },
            "invalid country code 'xx': must be an ISO 3166-1 alpha-2 code (2 uppercase ASCII letters)",
        ),
        (
            RegistryValidationError::MissingRequiredField("itemId".into()),
            "required field 'itemId' is empty",
        ),
        (
            RegistryValidationError::GranularityMismatch {
                granularity: "model",
                identifier: "batch identifier",
            },
            "a 'model'-level registration must not carry a 'batch identifier'",
        ),
        (
            RegistryValidationError::InvalidCommodityCode { value: "12".into() },
            "invalid commodity code '12': expected 6 (HS), 8 (CN) or 10 (TARIC) digits",
        ),
        (
            RegistryValidationError::InsecureBackupUrl {
                value: "http://example.com/b".into(),
            },
            "back-up URL 'http://example.com/b' must be https://",
        ),
        (
            RegistryValidationError::ProductIdentifierTooLong {
                chars: 300,
                max: 256,
            },
            "unique product identifier is 300 characters; the registry accepts 256",
        ),
        (
            RegistryValidationError::EmptySubmission,
            "a submission must carry at least one passport",
        ),
        (
            RegistryValidationError::SubmissionTooLarge {
                count: 101,
                max: 100,
            },
            "submission carries 101 passports; the registry accepts 100 per submission",
        ),
        (
            RegistryValidationError::SubmissionPassportInvalid {
                index: 3,
                cause: Box::new(RegistryValidationError::EmptySubmission),
            },
            "passport at index 3 is invalid, so the whole submission is refused: \
             a submission must carry at least one passport",
        ),
        (
            RegistryValidationError::UnmappedIdentifierScheme {
                identifier: "urn:x:1".into(),
            },
            "'urn:x:1' is under an EN 18219 scheme this crate has no registry scheme value for",
        ),
        (
            RegistryValidationError::DuplicateProductIdentifier {
                first: 0,
                second: 2,
            },
            "passports at index 0 and 2 carry the same unique product identifier",
        ),
        (
            RegistryValidationError::InvalidProductIdentifierUrl {
                value: "abc".into(),
                reason: "is not an absolute URL",
            },
            "unique product identifier 'abc' is not an absolute URL",
        ),
        (
            RegistryValidationError::MixedProductGroups {
                index: 1,
                first: "BATTERIES".into(),
                other: "TEXTILES".into(),
            },
            "one submission names one product group: passport at index 1 is of 'TEXTILES', \
             not 'BATTERIES'",
        ),
        (
            RegistryValidationError::IdentifierTooLong {
                field: "modelIdentifier",
                chars: 2001,
                max: 2000,
            },
            "modelIdentifier is 2001 characters; the registry accepts 2000",
        ),
        (
            RegistryValidationError::InvalidRegistrationIdentifier {
                value: "URI-1".into(),
            },
            "'URI-1' is not a unique registration identifier: expected 30 characters such as \
             URI-JBSW-Y3DP-EHPK-3PXP-7K5A-7",
        ),
        (
            RegistryValidationError::ProofPredatesRegistration {
                registered_at: Utc.with_ymd_and_hms(2027, 1, 2, 3, 4, 5).unwrap(),
                generated_at: Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap(),
            },
            "the proof was generated at 2027-01-01 00:00:00 UTC, before the registration it reports \
             at 2027-01-02 03:04:05 UTC",
        ),
        (
            RegistryValidationError::Incoherent {
                field: "countryOfOrigin",
                registered: Some("DE".into()),
                in_passport: "FR".into(),
            },
            "the registration's countryOfOrigin is 'DE', and the passport states 'FR'",
        ),
        (
            RegistryValidationError::Incoherent {
                field: "countryOfOrigin",
                registered: None,
                in_passport: "FR".into(),
            },
            "the registration leaves out countryOfOrigin, which the passport states as 'FR'",
        ),
    ]
}

#[test]
fn every_registry_validation_error_renders_its_pinned_text() {
    for (error, expected) in validation_cases() {
        assert_eq!(error.to_string(), expected, "{error:?}");
    }
}

#[test]
fn a_registry_validation_error_has_no_source() {
    for (error, _) in validation_cases() {
        assert!(error.source().is_none(), "{error:?}");
    }
}

#[test]
fn an_eu_registry_error_renders_its_kind_and_message() {
    let error = EuRegistryError {
        kind: EuRegistryErrorKind::RateLimited,
        message: "slow down".into(),
        status_code: Some(429),
        registry_error_code: Some("R-1".into()),
    };
    assert_eq!(
        error.to_string(),
        "EU Registry error (RateLimited): slow down"
    );
    assert!(error.source().is_none());
}
