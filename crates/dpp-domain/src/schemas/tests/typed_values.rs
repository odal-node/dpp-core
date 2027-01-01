//! The schema and the Rust types agree on what a document reference, a symbol list and a
//! waste item may hold.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it,
//! and the two must give one answer. A value the schema accepts and the type refuses makes a
//! document that validates and then fails to read, which is the failure the typed date fields
//! once had.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use crate::document::{DocumentList, DocumentReference};
use crate::product_group::{BatteryData, ChemicalSymbols};
use crate::schemas::VersionedSchemaRegistry;

/// The five data points that link documents. Each holds a list of references.
pub(super) const DOCUMENT_KEYS: [&str; 5] = [
    "euDeclarationsOfConformity",
    "dismantlingInformationDocument",
    "sparePartsDocument",
    "safetyMeasuresDocument",
    "testReportDocument",
];

/// A digest in the one form both the schema of the five data points and the type accept.
pub(super) const DIGEST: &str = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";

/// A battery with the reference `member` as the only one of the list at `key`.
pub(super) fn battery_with_document(key: &str, member: Value) -> Value {
    battery_with(key, json!([member]))
}

/// A battery with the reference `member` where the schema has one reference and not a list, the
/// public study of the carbon footprint declaration.
pub(super) fn battery_with_study(member: Value) -> Value {
    battery_with(
        "carbonFootprintDeclaration",
        json!({ "publicStudyDocument": member }),
    )
}

/// A battery that validates against the current schema, with `member` set at `key`.
pub(super) fn battery_with(key: &str, member: Value) -> Value {
    let mut value =
        serde_json::to_value(crate::test_support::sample_battery_data()).expect("serialises");
    value[key] = member;
    value
}

pub(super) fn schema_accepts(instance: &Value) -> bool {
    let registry = VersionedSchemaRegistry::new();
    let (version, _) = registry.latest("battery").expect("battery schema exists");
    registry.validate("battery", version, instance).is_ok()
}

#[test]
fn the_baseline_battery_validates_and_reads() {
    let value = battery_with("batteryModelId", json!("LFP-64-A"));
    assert!(schema_accepts(&value));
    assert!(serde_json::from_value::<BatteryData>(value).is_ok());
}

/// The links a locator check was written for: an empty host, a host emptied by user
/// information or a port, the scheme in any letter case, and a plain valid link.
const URLS: [&str; 22] = [
    "https://example.com/doc.pdf",
    "http://example.com",
    "HTTPS://Example.com/Doc.PDF",
    "Http://example.com/x?q#f",
    "https://user@example.com/doc.pdf",
    "https://user:secret@example.com:8443/doc.pdf",
    "https://[::1]/doc.pdf",
    "https://example.com:8443",
    "https:///doc.pdf",
    "https://",
    "https://?q",
    "https://#f",
    "https://user@/doc.pdf",
    "https://@/doc.pdf",
    "https://user@@/doc.pdf",
    "https://:443/doc.pdf",
    "https://user@:443/doc.pdf",
    "ftp://example.com/doc.pdf",
    "example.com/doc.pdf",
    "https://example.com/a b",
    "https://example.com/ü",
    "https://exämple.com/",
];

#[test]
fn the_schema_and_the_type_agree_on_which_links_are_locators() {
    for key in DOCUMENT_KEYS {
        for url in URLS {
            let member = json!({ "url": url, "mediaType": "application/pdf", "integrity": DIGEST });
            let by_schema = schema_accepts(&battery_with_document(key, member));
            let by_type = DocumentReference::new(url, "application/pdf", None, None).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {url:?}");
        }
    }
    // Both ends of the corpus are as expected, so agreeing on refusing everything would fail.
    let accepted = URLS
        .iter()
        .filter(|url| DocumentReference::new(**url, "application/pdf", None, None).is_ok())
        .count();
    assert_eq!(accepted, 8);
}

#[test]
fn the_schema_and_the_type_agree_on_which_media_types_are_names() {
    for media_type in [
        "application/pdf",
        "text/html",
        "image/svg+xml",
        "APPLICATION/PDF",
        "pdf",
        "",
        "application/",
        "/pdf",
        "application/pdf; charset=utf-8",
        "application/pdf/x",
        " application/pdf",
        "application/pdf ",
    ] {
        let member = json!({
            "url": "https://example.com/d",
            "mediaType": media_type,
            "integrity": DIGEST
        });
        let by_schema = schema_accepts(&battery_with_document("testReportDocument", member));
        let by_type =
            DocumentReference::new("https://example.com/d", media_type, None, None).is_ok();
        assert_eq!(by_schema, by_type, "{media_type:?}");
    }
}

/// A title is absent, null or says something. Blank is refused by both.
#[test]
fn the_schema_and_the_type_agree_on_blank_titles() {
    for key in DOCUMENT_KEYS {
        for title in [
            json!("Declaration"),
            json!(" Declaration "),
            json!(""),
            json!(" "),
            json!("\t\n"),
            json!("\u{a0}"),
        ] {
            let member = json!({
                "url": "https://example.com/d",
                "mediaType": "text/html",
                "title": title,
                "integrity": DIGEST
            });
            let by_schema = schema_accepts(&battery_with_document(key, member));
            let text = title.as_str().map(str::to_owned);
            let by_type =
                DocumentReference::new("https://example.com/d", "text/html", text, None).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {title}");
        }
        // Absent is fine to both; a stored null reads as absent.
        let absent = json!({
            "url": "https://example.com/d",
            "mediaType": "text/html",
            "integrity": DIGEST
        });
        assert!(schema_accepts(&battery_with_document(key, absent.clone())));
        let mut null = absent;
        null["title"] = Value::Null;
        assert!(serde_json::from_value::<DocumentReference>(null.clone()).is_ok());
        // The schema allows the null for one reference and not inside a list, where it would
        // be a reference the schema's `uniqueItems` tells apart from the same one without it
        // and the type reads as equal.
        assert!(
            !schema_accepts(&battery_with_document(key, null.clone())),
            "{key}"
        );
        assert!(schema_accepts(&battery_with_study(null)));
    }
}

#[test]
fn the_schema_and_the_type_agree_that_a_symbol_is_stated_once() {
    for symbols in [
        json!(["cadmiumSymbol"]),
        json!(["leadSymbol", "cadmiumSymbol"]),
        json!(["cadmiumSymbol", "cadmiumSymbol"]),
        json!(["leadSymbol", "cadmiumSymbol", "leadSymbol"]),
        json!(["cadmiumSymbol", "mercurySymbol"]),
    ] {
        let by_schema = schema_accepts(&battery_with("chemicalSymbols", symbols.clone()));
        let by_type = serde_json::from_value::<ChemicalSymbols>(symbols.clone()).is_ok();
        assert_eq!(by_schema, by_type, "{symbols}");
    }
}

/// The digests Subresource Integrity allows, and the ways a value falls short of one hash in
/// the narrow form: another algorithm, the wrong length, the wrong padding, the URL-safe
/// alphabet, a list, an option, and stray whitespace.
fn integrity_values() -> Vec<String> {
    let sha256 = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
    let sha384 = format!("sha384-{}", "Ab+/".repeat(16));
    let sha512 = format!("sha512-{}==", "Ab+/".repeat(21) + "Ab");
    vec![
        sha256.to_owned(),
        sha384.clone(),
        sha512.clone(),
        sha256.replace('=', ""),
        sha256.replace('=', "=="),
        sha256.replace('+', "-"),
        sha256.replace('/', "_"),
        sha256.replace("sha256", "SHA256"),
        sha256.replace("sha256", "sha1"),
        sha256.replace("sha256-", ""),
        sha256.replace("sha256-", "sha384-"),
        format!("{sha256} "),
        format!(" {sha256}"),
        format!("{sha256}\n"),
        format!("{sha256} {sha384}"),
        format!("{sha384}?ct=application/pdf"),
        sha384.replace("Ab+/", "Ab+*"),
        sha384[..sha384.len() - 1].to_owned(),
        format!("{sha384}A"),
        sha512.replace("==", "="),
        sha512.replace("==", ""),
        format!("{sha512}="),
        String::new(),
    ]
}

/// The type takes each digest Subresource Integrity allows, and so does the schema for a document
/// no data point of the Commission's model carries. The five data points take SHA-256 only, the one
/// algorithm that model and this syntax both have, so there the schema is the stricter side.
#[test]
fn the_schema_and_the_type_agree_on_which_integrity_values_are_one_hash() {
    for integrity in integrity_values() {
        let member = json!({
            "url": "https://example.com/d",
            "mediaType": "application/pdf",
            "integrity": integrity
        });
        let by_type = serde_json::from_value::<DocumentReference>(member.clone()).is_ok();
        for battery in [
            battery_with_study(member.clone()),
            battery_with_document("dueDiligenceAssurances", member.clone()),
        ] {
            assert_eq!(schema_accepts(&battery), by_type, "{integrity:?}");
        }
        for key in DOCUMENT_KEYS {
            assert_eq!(
                schema_accepts(&battery_with_document(key, member.clone())),
                by_type && integrity.starts_with("sha256-"),
                "{key}: {integrity:?}"
            );
        }
    }
    // A digest is owed at the five, so one that is absent or null is refused there. Elsewhere it
    // is optional, and a stored null reads as absent.
    let absent = json!({ "url": "https://example.com/d", "mediaType": "application/pdf" });
    let mut null = absent.clone();
    null["integrity"] = Value::Null;
    for member in [absent, null] {
        assert!(serde_json::from_value::<DocumentReference>(member.clone()).is_ok());
        assert!(schema_accepts(&battery_with_study(member.clone())));
        for key in DOCUMENT_KEYS {
            assert!(
                !schema_accepts(&battery_with_document(key, member.clone())),
                "{key}"
            );
        }
    }
    // Both ends of the corpus are as expected, so agreeing on refusing everything would fail.
    let accepted = integrity_values()
        .into_iter()
        .filter(|i| {
            DocumentReference::new("https://example.com/d", "text/html", None, Some(i.clone()))
                .is_ok()
        })
        .count();
    assert_eq!(accepted, 3);
}

/// Every place a reference sits declares one of two patterns: SHA-256 at the five data points,
/// and any digest of the syntax at the assurances, the study and the review report.
#[test]
fn every_place_a_reference_sits_declares_one_of_two_integrity_patterns() {
    let registry = VersionedSchemaRegistry::new();
    let (_, schema) = registry.latest("battery").expect("battery schema exists");
    let schema: Value = serde_json::from_str(schema).expect("the schema is JSON");
    let mut patterns = Vec::new();
    collect_integrity_patterns(&schema, &mut patterns);
    let (sha256, any): (Vec<_>, Vec<_>) = patterns
        .into_iter()
        .partition(|pattern| !pattern.contains("sha512"));
    assert_eq!((sha256.len(), any.len()), (5, 3));
    for mut same in [sha256, any] {
        same.dedup();
        assert_eq!(same.len(), 1, "{same:?}");
    }
}

fn collect_integrity_patterns(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            if let Some(pattern) = map
                .get("integrity")
                .and_then(|i| i.get("pattern"))
                .and_then(Value::as_str)
            {
                out.push(pattern.to_owned());
            }
            map.values()
                .for_each(|v| collect_integrity_patterns(v, out));
        }
        Value::Array(items) => items
            .iter()
            .for_each(|v| collect_integrity_patterns(v, out)),
        _ => {}
    }
}

/// A list of references is never empty and never repeats, in the schema and in the type, and a
/// reference that differs in any member is another reference to both.
#[test]
fn the_schema_and_the_type_agree_on_which_lists_of_references_are_valid() {
    let reference = |name: &str| {
        json!({
            "url": format!("https://example.com/{name}"),
            "mediaType": "application/pdf",
            "integrity": DIGEST
        })
    };
    let (a, b) = (reference("a"), reference("b"));
    let mut titled = a.clone();
    titled["title"] = json!("A");
    let mut other_digest = a.clone();
    other_digest["integrity"] = json!(DIGEST.replace("47DE", "48DE"));
    let mut other_type = a.clone();
    other_type["mediaType"] = json!("text/html");
    // The same reference with its members in another order is the same reference.
    let reordered = json!({
        "integrity": DIGEST,
        "mediaType": "application/pdf",
        "url": "https://example.com/a"
    });

    let cases = [
        (json!([a.clone()]), true),
        (json!([a.clone(), b.clone()]), true),
        (json!([a.clone(), titled]), true),
        (json!([a.clone(), other_digest]), true),
        (json!([a.clone(), other_type]), true),
        (json!([]), false),
        (json!([a.clone(), a.clone()]), false),
        (json!([a.clone(), b, a.clone()]), false),
        (json!([a.clone(), reordered]), false),
        // The single object of the shape before the list.
        (a.clone(), false),
        (json!("https://example.com/a"), false),
    ];
    for key in DOCUMENT_KEYS {
        for (list, valid) in &cases {
            let by_schema = schema_accepts(&battery_with(key, list.clone()));
            let by_type = serde_json::from_value::<DocumentList>(list.clone()).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {list}");
            assert_eq!(by_schema, *valid, "{key}: {list}");
        }
    }
    // One reference is not a list at the key that holds one.
    assert!(!schema_accepts(&battery_with_study(json!([a.clone()]))));
    assert!(serde_json::from_value::<DocumentReference>(json!([a])).is_err());
}
