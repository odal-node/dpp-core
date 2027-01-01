//! The schema and the Rust types agree on which language tags a document reference may hold,
//! and on which texts keyed by language the battery's fifteen such values may hold.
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

use super::typed_values::{
    DIGEST, DOCUMENT_KEYS, battery_with, battery_with_document, battery_with_study, schema_accepts,
};
use crate::document::DocumentReference;
use crate::product_group::BatteryData;
use crate::schemas::VersionedSchemaRegistry;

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
        "language": language,
        "integrity": DIGEST
    })
}

fn by_type(language: &str) -> bool {
    serde_json::from_value::<DocumentReference>(reference(language)).is_ok()
}

fn by_schema(key: &str, language: &str) -> bool {
    schema_accepts(&battery_with_document(key, reference(language)))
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
    let mut null = reference("en-IE");
    null["language"] = serde_json::Value::Null;
    assert!(serde_json::from_value::<DocumentReference>(null.clone()).is_ok());
    assert!(schema_accepts(&battery_with_study(null.clone())));
    // Inside a list the schema does not allow a null member, as for a title.
    assert!(!schema_accepts(&battery_with_document(
        "testReportDocument",
        null
    )));
}

// ── The fifteen texts keyed by language ──────────────────────────────────────────────────────

/// The ten items of the waste-battery information.
const WASTE_ITEMS: [&str; 10] = [
    "endUserRoleInWastePrevention",
    "endUserRoleInSeparateCollection",
    "separateCollectionPoints",
    "takeBackCollectionPoints",
    "preparationForReuseFacilities",
    "preparationForRepurposingFacilities",
    "wasteBatteryTreatmentFacilities",
    "wasteBatterySafetyInstructions",
    "batteryLabelSymbolMeaning",
    "batterySubstancesImpact",
];

/// The fifteen values the schema marks `x-multilingual`, as the path of each from the top of
/// the battery's data.
fn multilingual_paths() -> Vec<String> {
    let mut paths: Vec<String> = WASTE_ITEMS
        .iter()
        .map(|item| format!("wasteBatteryManagement.{item}"))
        .collect();
    paths.extend(
        [
            "detailedComposition",
            "extinguishingAgent",
            "cycleLifeReferenceTest",
            "notInUseTemperatureRangeTest",
            "usageHistory.negativeEventsDescription",
        ]
        .map(str::to_owned),
    );
    paths
}

/// A battery with `value` at `path`, as a dotted path of at most two segments.
fn battery_with_text(path: &str, value: serde_json::Value) -> serde_json::Value {
    match path.split_once('.') {
        None => battery_with(path, value),
        Some((parent, member)) => battery_with(parent, json!({ member: value })),
    }
}

fn read_by_type(battery: serde_json::Value) -> bool {
    serde_json::from_value::<BatteryData>(battery).is_ok()
}

/// What a text keyed by language holds, judged by both, and the answer they give.
const TEXT_CASES: [(&str, bool); 19] = [
    (r#"{"en-IE": "None recorded"}"#, true),
    (r#"{"EN-ie": "None recorded"}"#, true),
    (
        r#"{"en-IE": "None", "ga-IE": "Aon", "de-AT": "Keine"}"#,
        true,
    ),
    (r#"{"en-IE": "  padded  "}"#, true),
    ("null", true),
    ("{}", false),
    (r#"{"en": "None recorded"}"#, false),
    (r#"{"en-GB-oxendict": "None recorded"}"#, false),
    (r#"{"zh-Hant-TW": "None recorded"}"#, false),
    (r#"{"EN_IE": "None recorded"}"#, false),
    (r#"{"en-IE ": "None recorded"}"#, false),
    (r#"{"en-IE": ""}"#, false),
    (r#"{"en-IE": " "}"#, false),
    (r#"{"en-IE": "\t\n"}"#, false),
    (r#"{"en-IE": null}"#, false),
    (r#"{"en-IE": 7}"#, false),
    (r#"{"en-IE": ["None recorded"]}"#, false),
    (r#""None recorded""#, false),
    (r#"["None recorded"]"#, false),
];

#[test]
fn the_schema_and_the_type_agree_on_what_a_text_keyed_by_language_holds() {
    for path in multilingual_paths() {
        for (text, valid) in TEXT_CASES {
            let value: serde_json::Value = serde_json::from_str(text).expect("JSON");
            let battery = battery_with_text(&path, value);
            assert_eq!(schema_accepts(&battery), valid, "{path}: schema: {text}");
            assert_eq!(read_by_type(battery), valid, "{path}: type: {text}");
        }
    }
}

/// The gaps the schema leaves, pinned. A JSON Schema cannot hold the assigned ISO 639-1 and
/// ISO 3166-1 codes without restating both lists, so it checks the shape of a tag and the
/// type checks the codes, as the detergent schema's country of origin does for ISO 3166-1.
/// And it cannot say that two keys are one tag in two letter cases, since `propertyNames`
/// judges one key at a time. In each case the schema accepts a document the type refuses, so a
/// document can validate and then fail to read. Nothing the type writes is in a gap.
const GAPS: [&str; 8] = [
    // A language no registry assigns, a withdrawn one, a country no registry assigns and a
    // reserved one.
    r#"{"zz-IE": "None recorded"}"#,
    r#"{"iw-IL": "None recorded"}"#,
    r#"{"en-ZZ": "None recorded"}"#,
    r#"{"en-UK": "None recorded"}"#,
    // The same tag in two letter cases.
    r#"{"en-IE": "one", "EN-ie": "two"}"#,
    r#"{"en-IE": "one", "en-ie": "two"}"#,
    r#"{"de-AT": "eins", "DE-AT": "zwei"}"#,
    // One good entry beside one that is not assigned.
    r#"{"en-IE": "None recorded", "sh-RS": "Nema"}"#,
];

#[test]
fn a_tag_the_schema_cannot_judge_is_the_gap_between_the_two() {
    for path in multilingual_paths() {
        for text in GAPS {
            let value: serde_json::Value = serde_json::from_str(text).expect("JSON");
            let battery = battery_with_text(&path, value);
            assert!(
                schema_accepts(&battery),
                "{path}: the schema refuses {text}"
            );
            assert!(!read_by_type(battery), "{path}: the type reads {text}");
        }
    }
}

/// Whether v2.12.0, the last version that has the superseded keys, accepts `battery`, with the
/// chemistry as that version states it.
fn accepted_by_v2_12(battery: &serde_json::Value) -> bool {
    let mut battery = battery.clone();
    battery["batteryChemistry"] = json!("LFP");
    VersionedSchemaRegistry::new()
        .validate_strict("battery", "2.12.0", &battery)
        .is_ok()
}

/// A plain string never gets a language: each superseded key is a plain string in the last version
/// that has it and in the type, and refuses a language map.
#[test]
fn a_superseded_key_stays_plain_and_refuses_a_text_keyed_by_language() {
    for key in [
        "usableExtinguishingAgent",
        "expectedLifetimeReferenceTest",
        "notInUseTemperatureReferenceTest",
    ] {
        let plain = battery_with(key, json!("IEC 62660-1"));
        assert!(accepted_by_v2_12(&plain), "{key}");
        assert!(read_by_type(plain), "{key}");
        let keyed = battery_with(key, json!({ "en-IE": "IEC 62660-1" }));
        assert!(!accepted_by_v2_12(&keyed), "{key}");
        assert!(!read_by_type(keyed), "{key}");
    }
    // The negative events stay a list of texts, and the successor is one text, not a list.
    let events = |value| battery_with("usageHistory", json!({ "negativeEvents": value }));
    let successor = |value| {
        battery_with(
            "usageHistory",
            json!({ "negativeEventsDescription": value }),
        )
    };
    for (battery, valid) in [
        (events(json!(["collision"])), true),
        (events(json!({ "en-IE": "collision" })), false),
        (successor(json!({ "en-IE": "collision" })), true),
        (successor(json!(["collision"])), false),
        (successor(json!("collision")), false),
    ] {
        assert_eq!(accepted_by_v2_12(&battery), valid, "{battery}");
        assert_eq!(read_by_type(battery.clone()), valid, "{battery}");
    }
}

/// Every one of the fifteen is marked `x-multilingual` in v2.12.0, which added them, and in every
/// version after it. Nothing else is, and no earlier version marks any: a key that was plain in a
/// released version has not become a language map.
#[test]
fn exactly_the_fifteen_values_are_marked_multilingual() {
    fn marked(node: &serde_json::Value, path: &str, out: &mut Vec<String>) {
        let Some(properties) = node
            .get("properties")
            .and_then(serde_json::Value::as_object)
        else {
            return;
        };
        for (name, member) in properties {
            let here = if path.is_empty() {
                name.clone()
            } else {
                format!("{path}.{name}")
            };
            if member.get("x-multilingual") == Some(&json!(true)) {
                out.push(here.clone());
            }
            marked(member, &here, out);
            if let Some(items) = member.get("items") {
                marked(items, &here, out);
            }
        }
    }
    let registry = VersionedSchemaRegistry::new();
    for (group, version) in registry.list() {
        let schema: serde_json::Value =
            serde_json::from_str(registry.get(group, version).expect("held")).expect("JSON");
        let mut found = Vec::new();
        marked(&schema, "", &mut found);
        found.sort();
        let since = semver::Version::new(2, 12, 0);
        let mut expected = if group == "battery" && *version >= since {
            multilingual_paths()
        } else {
            Vec::new()
        };
        expected.sort();
        assert_eq!(found, expected, "{group} {version}");
    }
}

/// A key new in v2.12.0 carries the class of the key it supersedes, and the successor of the
/// negative events carries its personal-data mark too. v2.12.0 is the one version with both.
#[test]
fn a_successor_carries_the_class_and_the_personal_data_mark_of_its_legacy_key() {
    let registry = VersionedSchemaRegistry::new();
    let schema = registry
        .get("battery", &semver::Version::new(2, 12, 0))
        .expect("the schema is held");
    let schema: serde_json::Value = serde_json::from_str(schema).expect("JSON");
    let properties = &schema["properties"];
    for (successor, legacy) in [
        ("extinguishingAgent", "usableExtinguishingAgent"),
        ("cycleLifeReferenceTest", "expectedLifetimeReferenceTest"),
        (
            "notInUseTemperatureRangeTest",
            "notInUseTemperatureReferenceTest",
        ),
    ] {
        assert_eq!(
            properties[successor]["x-disclosure"], properties[legacy]["x-disclosure"],
            "{successor}"
        );
        assert!(properties[successor].get("x-personal-data").is_none());
    }
    let usage = &properties["usageHistory"]["properties"];
    assert_eq!(
        usage["negativeEventsDescription"]["x-disclosure"],
        usage["negativeEvents"]["x-disclosure"]
    );
    assert_eq!(usage["negativeEvents"]["x-personal-data"], json!(true));
    assert_eq!(
        usage["negativeEventsDescription"]["x-personal-data"],
        json!(true)
    );
}
