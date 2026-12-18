//! What a [`LocalizedText`] accepts on the way in and on the way back, and what it writes.

use dpp_rules::common::language::LanguageTagRejection;
use serde_json::json;

use super::super::{LocalizedText, LocalizedTextError};

fn text(entries: &[(&str, &str)]) -> LocalizedText {
    LocalizedText::new(entries.iter().copied()).expect("a text")
}

#[test]
fn a_text_reads_back_what_it_was_given() {
    let text = text(&[
        ("en-IE", "None recorded"),
        ("ga-IE", "Níl aon cheann taifeadta"),
    ]);
    assert_eq!(text.get("en-IE"), Some("None recorded"));
    assert_eq!(text.get("ga-IE"), Some("Níl aon cheann taifeadta"));
    assert_eq!(text.get("de-DE"), None);
    assert_eq!(text.iter().count(), 2);
}

#[test]
fn it_writes_the_commissions_object_with_the_tags_in_order() {
    let text = text(&[
        ("sv-SE", "Ingen"),
        ("en-IE", "None recorded"),
        ("de-AT", "Keine"),
    ]);
    let written = serde_json::to_string(&text).expect("serialises");
    assert_eq!(
        written,
        r#"{"de-AT":"Keine","en-IE":"None recorded","sv-SE":"Ingen"}"#
    );
    // The order does not depend on the order the entries were given in.
    let again = LocalizedText::new([
        ("en-IE", "None recorded"),
        ("de-AT", "Keine"),
        ("sv-SE", "Ingen"),
    ])
    .expect("a text");
    assert_eq!(serde_json::to_string(&again).expect("serialises"), written);
    assert_eq!(again, text);
}

#[test]
fn a_tag_is_read_without_regard_to_case_and_stored_in_canonical_case() {
    let text = text(&[("EN-ie", "None recorded")]);
    assert_eq!(
        serde_json::to_value(&text).expect("serialises"),
        json!({ "en-IE": "None recorded" })
    );
    assert_eq!(text.get("en-IE"), Some("None recorded"));
    assert_eq!(text.get("EN-IE"), Some("None recorded"));
    assert_eq!(text.get("en-ie"), Some("None recorded"));
    // A value that is not a tag finds nothing, and does not panic.
    assert_eq!(text.get("en"), None);
    assert_eq!(text.get(""), None);

    let read: LocalizedText =
        serde_json::from_value(json!({ "DE-at": "Keine" })).expect("a stored text");
    assert_eq!(
        serde_json::to_value(read).expect("serialises"),
        json!({ "de-AT": "Keine" })
    );
}

#[test]
fn a_text_in_no_language_is_refused() {
    assert_eq!(
        LocalizedText::new(Vec::<(&str, &str)>::new()),
        Err(LocalizedTextError::Empty)
    );
    assert!(serde_json::from_value::<LocalizedText>(json!({})).is_err());
}

#[test]
fn a_key_that_is_not_a_language_and_a_country_is_refused() {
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
            LocalizedText::new([(tag, "text")]),
            Err(LocalizedTextError::Tag {
                tag: tag.to_owned(),
                reason
            }),
            "{tag:?}"
        );
        assert!(
            serde_json::from_value::<LocalizedText>(json!({ tag: "text" })).is_err(),
            "{tag:?}"
        );
    }
}

#[test]
fn two_tags_that_differ_only_in_case_are_one_tag_and_a_map_holding_both_is_refused() {
    assert_eq!(
        LocalizedText::new([("en-IE", "one"), ("EN-ie", "two")]),
        Err(LocalizedTextError::RepeatedTag {
            tag: "en-IE".to_owned()
        })
    );
    // Neither text is dropped silently on read either.
    assert!(
        serde_json::from_value::<LocalizedText>(json!({ "en-IE": "one", "en-ie": "two" })).is_err()
    );
}

#[test]
fn a_blank_text_is_refused() {
    for blank in ["", " ", "\t\n"] {
        assert_eq!(
            LocalizedText::new([("en-IE", "kept"), ("de-DE", blank)]),
            Err(LocalizedTextError::BlankText {
                tag: "de-DE".to_owned()
            }),
            "{blank:?}"
        );
        assert!(
            serde_json::from_value::<LocalizedText>(json!({ "de-DE": blank })).is_err(),
            "{blank:?}"
        );
    }
}

#[test]
fn a_text_that_is_not_text_is_refused_on_read() {
    for bad in [
        json!(null),
        json!("None recorded"),
        json!(["None recorded"]),
        json!({ "en-IE": null }),
        json!({ "en-IE": 7 }),
        json!({ "en-IE": ["None recorded"] }),
        json!({ "en-IE": { "en-IE": "None recorded" } }),
    ] {
        assert!(
            serde_json::from_value::<LocalizedText>(bad.clone()).is_err(),
            "{bad}"
        );
    }
}

#[test]
fn the_text_is_kept_as_written() {
    let padded = text(&[("en-IE", "  Two lines\nof text  ")]);
    assert_eq!(padded.get("en-IE"), Some("  Two lines\nof text  "));
}

#[test]
fn a_text_survives_a_round_trip() {
    let text = text(&[("en-IE", "None recorded"), ("fr-FR", "Aucun")]);
    let back: LocalizedText =
        serde_json::from_value(serde_json::to_value(&text).expect("serialises")).expect("reads");
    assert_eq!(back, text);
}

/// Two texts that differ in any entry are two texts.
#[test]
fn every_entry_is_part_of_the_text() {
    let one = text(&[("en-IE", "None recorded")]);
    assert_ne!(one, text(&[("en-IE", "None")]));
    assert_ne!(one, text(&[("en-GB", "None recorded")]));
    assert_ne!(one, text(&[("en-IE", "None recorded"), ("ga-IE", "Aon")]));
    assert_eq!(one, text(&[("en-ie", "None recorded")]));
}
