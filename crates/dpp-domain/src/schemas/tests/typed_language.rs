//! The schema and the Rust types agree on which language tags a document reference may hold.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it.
//! The schema checks the shape of a tag: two ASCII letters, a hyphen and two ASCII letters,
//! in any letter case. The type checks the same shape and, beyond it, that each half is an
//! assigned code. A JSON Schema pattern cannot hold a list of assigned codes without
//! restating it, so the tables stay in the type: the detergent schema's country of origin,
//! `^[A-Z]{2}$`, leaves its ISO 3166-1 check to the type the same way. A tag of the right
//! shape that is not assigned is therefore accepted by the schema and refused by the type,
//! which is the one direction the schema is the lenient side, and the cases below pin it.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::json;

use super::typed_values::{battery_with, schema_accepts};
use crate::document::DocumentReference;

/// The five properties that hold document references.
const DOCUMENT_KEYS: [&str; 5] = [
    "euDeclarationOfConformityDocument",
    "dismantlingInformationDocument",
    "sparePartsDocument",
    "safetyMeasuresDocument",
    "testReportDocument",
];

/// Tags of the right shape that the type refuses and the schema cannot: a language or a
/// country no registry assigns, or one it withdrew or only reserves.
const SHAPE_ONLY: [&str; 8] = [
    "zz-IE", "en-ZZ", "en-UK", "en-EU", "iw-IL", "in-ID", "sh-RS", "xx-yy",
];

/// Tags both refuse, because of their shape.
const REFUSED_BY_SHAPE: [&str; 13] = [
    "en",
    "EN",
    "en-",
    "en-GB-oxendict",
    "zh-Hant-TW",
    "EN_IE",
    "en-IE ",
    " en-IE",
    "en-IE\n",
    "e1-IE",
    "en-I1",
    "",
    "en-IÉ",
];

/// Tags both accept, in each letter case.
const ACCEPTED: [&str; 7] = [
    "en-IE", "EN-IE", "en-ie", "En-iE", "de-AT", "ga-IE", "mt-MT",
];

fn reference(language: &str) -> serde_json::Value {
    json!({
        "url": "https://example.com/d",
        "mediaType": "application/pdf",
        "language": language
    })
}

fn by_type(language: &str) -> bool {
    serde_json::from_value::<DocumentReference>(reference(language)).is_ok()
}

fn by_schema(key: &str, language: &str) -> bool {
    let member = reference(language);
    let value = if key == "euDeclarationOfConformityDocument" {
        member
    } else {
        json!([member])
    };
    schema_accepts(&battery_with(key, value))
}

#[test]
fn the_schema_and_the_type_agree_on_the_shape_of_a_language_tag() {
    for key in DOCUMENT_KEYS {
        for tag in ACCEPTED {
            assert!(by_schema(key, tag), "{key}: the schema refuses {tag:?}");
            assert!(by_type(tag), "{key}: the type refuses {tag:?}");
        }
        for tag in REFUSED_BY_SHAPE {
            assert!(!by_schema(key, tag), "{key}: the schema accepts {tag:?}");
            assert!(!by_type(tag), "{key}: the type accepts {tag:?}");
        }
    }
}

/// The gap the schema leaves, pinned: the schema accepts a tag of the right shape that the
/// type refuses, because the assigned codes live in the type. The schema is the lenient side
/// here, so a document can validate and then fail to read. Nothing the type writes is in the
/// gap, since the type refuses it on the way in.
#[test]
fn a_tag_of_the_right_shape_that_is_not_assigned_is_the_gap_between_the_two() {
    for key in DOCUMENT_KEYS {
        for tag in SHAPE_ONLY {
            assert!(by_schema(key, tag), "{key}: the schema refuses {tag:?}");
            assert!(!by_type(tag), "{key}: the type accepts {tag:?}");
        }
    }
}

#[test]
fn a_null_language_reads_as_absent_where_the_schema_allows_it() {
    let null = json!({
        "url": "https://example.com/d",
        "mediaType": "application/pdf",
        "language": null
    });
    let null_in_list = null.clone();
    assert!(serde_json::from_value::<DocumentReference>(null.clone()).is_ok());
    assert!(schema_accepts(&battery_with(
        "euDeclarationOfConformityDocument",
        null.clone()
    )));
    // Inside a list the schema does not allow a null member, as for a title.
    assert!(!schema_accepts(&battery_with(
        "testReportDocument",
        json!([null_in_list])
    )));
}
