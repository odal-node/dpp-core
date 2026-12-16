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
use crate::product_group::{BatteryData, ChemicalSymbols, WasteBatteryManagement};
use crate::schemas::VersionedSchemaRegistry;

/// The five properties that hold document references.
const DOCUMENT_KEYS: [&str; 5] = [
    "euDeclarationOfConformityDocument",
    "dismantlingInformationDocument",
    "sparePartsDocument",
    "safetyMeasuresDocument",
    "testReportDocument",
];

/// The four of them whose point links several documents, and so hold a list of references.
const LIST_KEYS: [&str; 4] = [
    "dismantlingInformationDocument",
    "sparePartsDocument",
    "safetyMeasuresDocument",
    "testReportDocument",
];

/// A battery with the reference `member` at `key`: as the one reference, or as the only
/// member of the list where the key holds a list.
fn battery_with_document(key: &str, member: Value) -> Value {
    let value = if LIST_KEYS.contains(&key) {
        json!([member])
    } else {
        member
    };
    battery_with(key, value)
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
            let member = json!({ "url": url, "mediaType": "application/pdf" });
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
        let member = json!({ "url": "https://example.com/d", "mediaType": media_type });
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
            let member =
                json!({ "url": "https://example.com/d", "mediaType": "text/html", "title": title });
            let by_schema = schema_accepts(&battery_with_document(key, member));
            let text = title.as_str().map(str::to_owned);
            let by_type =
                DocumentReference::new("https://example.com/d", "text/html", text, None).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {title}");
        }
        // Absent is fine to both; a stored null reads as absent.
        let absent = json!({ "url": "https://example.com/d", "mediaType": "text/html" });
        assert!(schema_accepts(&battery_with_document(key, absent)));
        let null =
            json!({ "url": "https://example.com/d", "mediaType": "text/html", "title": null });
        assert!(serde_json::from_value::<DocumentReference>(null.clone()).is_ok());
        // The schema allows the null for one reference and not inside a list, where it would
        // be a reference the schema's `uniqueItems` tells apart from the same one without it
        // and the type reads as equal.
        assert_eq!(
            schema_accepts(&battery_with_document(key, null)),
            !LIST_KEYS.contains(&key),
            "{key}"
        );
    }
}

#[test]
fn the_schema_and_the_type_agree_that_a_symbol_is_stated_once() {
    for symbols in [
        json!(["cadmium"]),
        json!(["lead", "cadmium"]),
        json!(["cadmium", "cadmium"]),
        json!(["lead", "cadmium", "lead"]),
        json!(["cadmium", "mercury"]),
    ] {
        let by_schema = schema_accepts(&battery_with("chemicalSymbols", symbols.clone()));
        let by_type = serde_json::from_value::<ChemicalSymbols>(symbols.clone()).is_ok();
        assert_eq!(by_schema, by_type, "{symbols}");
    }
}

/// A waste item that is blank states nothing, and the schema refuses it, as the content gate
/// treats it as absent. One that says something validates and reads.
#[test]
fn a_blank_waste_item_is_refused_by_the_schema() {
    for blank in ["", " ", "\t\n"] {
        let block = json!({ "separateCollectionPoints": blank });
        assert!(
            !schema_accepts(&battery_with("wasteBatteryManagement", block)),
            "{blank:?}"
        );
    }
    let block = json!({ "separateCollectionPoints": "Municipal collection points." });
    assert!(schema_accepts(&battery_with(
        "wasteBatteryManagement",
        block.clone()
    )));
    assert!(serde_json::from_value::<WasteBatteryManagement>(block).is_ok());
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

#[test]
fn the_schema_and_the_type_agree_on_which_integrity_values_are_one_hash() {
    for key in DOCUMENT_KEYS {
        for integrity in integrity_values() {
            let member = json!({
                "url": "https://example.com/d",
                "mediaType": "application/pdf",
                "integrity": integrity
            });
            let by_schema = schema_accepts(&battery_with_document(key, member));
            let by_type = DocumentReference::new(
                "https://example.com/d",
                "application/pdf",
                None,
                Some(integrity.clone()),
            )
            .is_ok();
            assert_eq!(by_schema, by_type, "{key}: {integrity:?}");
        }
        // A stored null reads as absent. The schema allows it for one reference and, as for
        // a title, not inside a list.
        let null = json!({
            "url": "https://example.com/d",
            "mediaType": "application/pdf",
            "integrity": null
        });
        assert!(serde_json::from_value::<DocumentReference>(null.clone()).is_ok());
        assert_eq!(
            schema_accepts(&battery_with_document(key, null)),
            !LIST_KEYS.contains(&key),
            "{key}"
        );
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

/// Every place a reference sits, the carbon footprint declaration's two among them, carries
/// the member under one pattern.
#[test]
fn every_place_a_reference_sits_declares_the_same_integrity_pattern() {
    let registry = VersionedSchemaRegistry::new();
    let (_, schema) = registry.latest("battery").expect("battery schema exists");
    let schema: Value = serde_json::from_str(schema).expect("the schema is JSON");
    let mut patterns = Vec::new();
    collect_integrity_patterns(&schema, &mut patterns);
    // The five document keys, the due diligence assurances, the study and the review report.
    assert_eq!(patterns.len(), 8);
    patterns.dedup();
    assert_eq!(patterns.len(), 1, "{patterns:?}");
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
    let reference = |name: &str| json!({ "url": format!("https://example.com/{name}"), "mediaType": "application/pdf" });
    let (a, b) = (reference("a"), reference("b"));
    let digest = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
    let mut titled = a.clone();
    titled["title"] = json!("A");
    let mut sealed = a.clone();
    sealed["integrity"] = json!(digest);
    let mut other_type = a.clone();
    other_type["mediaType"] = json!("text/html");
    // The same reference with its members in another order is the same reference.
    let reordered = json!({ "mediaType": "application/pdf", "url": "https://example.com/a" });

    let cases = [
        (json!([a.clone()]), true),
        (json!([a.clone(), b.clone()]), true),
        (json!([a.clone(), titled]), true),
        (json!([a.clone(), sealed]), true),
        (json!([a.clone(), other_type]), true),
        (json!([]), false),
        (json!([a.clone(), a.clone()]), false),
        (json!([a.clone(), b, a.clone()]), false),
        (json!([a.clone(), reordered]), false),
        // The single object of the shape before the list.
        (a.clone(), false),
        (json!("https://example.com/a"), false),
    ];
    for key in LIST_KEYS {
        for (list, valid) in &cases {
            let by_schema = schema_accepts(&battery_with(key, list.clone()));
            let by_type = serde_json::from_value::<DocumentList>(list.clone()).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {list}");
            assert_eq!(by_schema, *valid, "{key}: {list}");
        }
    }
    // One reference is not a list at the key that holds one.
    let single = battery_with("euDeclarationOfConformityDocument", json!([a.clone()]));
    assert!(!schema_accepts(&single));
    assert!(serde_json::from_value::<DocumentReference>(json!([a])).is_err());
}
