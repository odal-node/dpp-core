//! What a [`DocumentReference`] accepts as the language of its document, on the way in and on
//! the way back, and what it writes.

use dpp_rules::common::language::LanguageTagRejection;
use serde_json::json;

use super::super::{DocumentReference, DocumentReferenceError};

fn bare() -> DocumentReference {
    DocumentReference::new(
        "https://example.com/docs/declaration.pdf",
        "application/pdf",
        None,
        None,
    )
    .expect("a reference")
}

#[test]
fn a_reference_states_no_language_unless_given_one() {
    assert_eq!(bare().language(), None);
    assert!(
        serde_json::to_value(bare())
            .expect("serialises")
            .get("language")
            .is_none()
    );
}

#[test]
fn a_language_is_stored_in_canonical_case_and_written_under_its_key() {
    for given in ["en-IE", "EN-ie", "en-ie", "En-iE"] {
        let reference = bare().with_language(given).expect("a language");
        assert_eq!(reference.language(), Some("en-IE"), "{given}");
        assert_eq!(
            serde_json::to_value(&reference).expect("serialises"),
            json!({
                "url": "https://example.com/docs/declaration.pdf",
                "mediaType": "application/pdf",
                "language": "en-IE"
            })
        );
    }
}

#[test]
fn a_language_that_is_not_a_language_and_a_country_is_refused() {
    for (tag, reason) in [
        ("en", LanguageTagRejection::Shape),
        ("en-GB-oxendict", LanguageTagRejection::Shape),
        ("zh-Hant-TW", LanguageTagRejection::Shape),
        ("EN_IE", LanguageTagRejection::Shape),
        ("", LanguageTagRejection::Shape),
        ("zz-IE", LanguageTagRejection::Language),
        ("en-ZZ", LanguageTagRejection::Country),
        ("en-UK", LanguageTagRejection::Country),
    ] {
        assert_eq!(
            bare().with_language(tag),
            Err(DocumentReferenceError::Language {
                language: tag.to_owned(),
                reason
            }),
            "{tag:?}"
        );
        let stored = json!({
            "url": "https://example.com/doc.pdf",
            "mediaType": "application/pdf",
            "language": tag
        });
        assert!(
            serde_json::from_value::<DocumentReference>(stored).is_err(),
            "{tag:?}"
        );
    }
}

#[test]
fn a_stored_language_reads_in_canonical_case_and_a_null_reads_as_absent() {
    let read: DocumentReference = serde_json::from_value(json!({
        "url": "https://example.com/doc.pdf",
        "mediaType": "application/pdf",
        "language": "DE-at"
    }))
    .expect("a stored reference");
    assert_eq!(read.language(), Some("de-AT"));

    let null: DocumentReference = serde_json::from_value(json!({
        "url": "https://example.com/doc.pdf",
        "mediaType": "application/pdf",
        "language": null
    }))
    .expect("null is absent");
    assert_eq!(null.language(), None);
}

#[test]
fn a_language_that_is_not_text_is_refused_on_read() {
    for bad in [
        json!(7),
        json!(["en-IE"]),
        json!({ "en-IE": "x" }),
        json!(true),
    ] {
        let stored = json!({
            "url": "https://example.com/doc.pdf",
            "mediaType": "application/pdf",
            "language": bad
        });
        assert!(
            serde_json::from_value::<DocumentReference>(stored).is_err(),
            "{bad}"
        );
    }
}

/// Two references that differ only in their language are two references: the language is part
/// of what the passport claims about the document.
#[test]
fn the_language_is_part_of_the_reference() {
    let with = |tag: Option<&str>| match tag {
        Some(tag) => bare().with_language(tag).expect("a language"),
        None => bare(),
    };
    assert_ne!(with(None), with(Some("en-IE")));
    assert_ne!(with(Some("en-IE")), with(Some("en-GB")));
    assert_eq!(with(Some("en-IE")), with(Some("EN-ie")));
}

#[test]
fn a_reference_with_a_language_survives_a_round_trip() {
    let reference = bare().with_language("ga-IE").expect("a language");
    let back: DocumentReference =
        serde_json::from_value(serde_json::to_value(&reference).expect("serialises"))
            .expect("reads");
    assert_eq!(back, reference);
}
