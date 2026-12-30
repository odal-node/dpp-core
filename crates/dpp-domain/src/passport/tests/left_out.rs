//! What `Passport::from_stored` leaves out of a document, and the refusal to
//! save a passport that lost something.

use serde_json::{Value, json};

use super::super::Passport;
use super::super::left_out::NESTED_OMITTED_WHEN_EMPTY;
use crate::catalog::ProductGroupCatalog;
use crate::error::DppError;
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::schemas::lens::LensRegistry;
use crate::status::PassportStatus;
use crate::test_support::{fully_populated_passport, sample_battery_data, sample_passport};

fn read(doc: Value) -> Passport {
    Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect("the document reads")
}

fn left_out(doc: Value) -> Vec<String> {
    read(doc).left_out.pointers().to_vec()
}

/// A stored battery passport at a schema version no build holds yet.
fn newer_battery() -> Value {
    let passport = Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(sample_battery_data()))),
        schema_version: "2.99.0".into(),
        ..sample_passport()
    };
    serde_json::to_value(passport).expect("serialises")
}

/// A stored passport that holds every envelope field, the lists inside the
/// results included, and no product group data.
fn full_envelope() -> Value {
    let mut passport = fully_populated_passport();
    passport.product_group_data = None;
    let mut doc = serde_json::to_value(passport).expect("serialises");
    doc["materials"] = json!([{"name": "Steel", "weightKg": 1.0}]);
    let finding = json!([{"code": "a", "field": "/a", "message": "a"}]);
    doc["complianceResult"]["violations"] = finding.clone();
    doc["complianceResult"]["warnings"] = finding;
    doc["repairabilityScore"]["criteria"] = json!([{"name": "a", "score": 1.0, "weight": 1.0}]);
    doc["lintResult"]["findings"] =
        json!([{"code": "a", "field": "/a", "severity": "WARNING", "message": "a"}]);
    assert!(left_out(doc.clone()).is_empty());
    doc
}

/// The pointer to every member and item of `value`, at any depth.
fn pointers(value: &Value, at: &mut String, out: &mut Vec<String>) {
    let members: Vec<(String, &Value)> = match value {
        Value::Object(members) => members.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => return,
    };
    for (step, member) in members {
        let end = at.len();
        at.push('/');
        at.push_str(&step);
        out.push(at.clone());
        pointers(member, at, out);
        at.truncate(end);
    }
}

#[test]
fn a_key_of_a_newer_build_is_named_wherever_it_sits() {
    let mut doc = newer_battery();
    doc["fieldOfTheFuture"] = "a".into();
    doc["manufacturer"]["fieldOfTheFuture"] = json!({"nested": true});
    doc["productGroupData"]["fieldOfTheFuture"] = json!([]);
    doc["materials"] = json!([
        {"name": "Steel", "weightKg": 1.0},
        {"name": "Copper", "weightKg": 1.0, "fieldOfTheFuture": 1},
    ]);
    assert_eq!(
        left_out(doc),
        [
            "/fieldOfTheFuture",
            "/manufacturer/fieldOfTheFuture",
            "/materials/1/fieldOfTheFuture",
            "/productGroupData/fieldOfTheFuture",
        ]
    );
}

/// A key is written as a JSON pointer, so one that holds `/` or `~` still names
/// one place.
#[test]
fn a_key_with_a_slash_is_escaped() {
    let mut doc = newer_battery();
    doc["a/b~c"] = 1.into();
    assert_eq!(left_out(doc), ["/a~1b~0c"]);
}

#[test]
fn a_value_read_as_the_catch_all_is_left_out() {
    let mut doc = newer_battery();
    doc["co2ePerUnit"] = json!({"valueKg": 1.0, "systemBoundary": "ISO-99999"});
    assert_eq!(left_out(doc), ["/co2ePerUnit/systemBoundary"]);
}

/// `Other` is a value of its own, so stating it is not the same as being read as it.
#[test]
fn a_value_stated_as_other_is_not_left_out() {
    let mut doc = newer_battery();
    doc["co2ePerUnit"] = json!({"valueKg": 1.0, "systemBoundary": "Other"});
    assert_eq!(left_out(doc), Vec::<String>::new());
}

/// A chemistry is free text in the schema, so one this build has no code for is kept as
/// declared, and the passport can be saved.
#[test]
fn a_chemistry_with_no_code_is_not_left_out() {
    let mut doc = newer_battery();
    doc["productGroupData"]["batteryChemistry"] = "Na-ion".into();
    let passport = read(doc);
    passport.check_nothing_left_out().expect("nothing is lost");
    let written = serde_json::to_value(&passport).unwrap();
    assert_eq!(written["productGroupData"]["batteryChemistry"], "Na-ion");
}

/// The comparison knows a swallowed value by the name of the variant that took
/// it. A catch-all under another name would let the value go unnoticed.
#[test]
fn every_catch_all_variant_is_called_other() {
    fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a source directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    let mut variants = 0;
    for file in files {
        let source = std::fs::read_to_string(&file).expect("a readable source file");
        let mut lines = source.lines().map(str::trim);
        while let Some(line) = lines.next() {
            if line == "#[serde(other)]" {
                assert_eq!(lines.next(), Some("Other,"), "{}", file.display());
                variants += 1;
            }
        }
    }
    assert!(variants > 0, "the scan read nothing");
}

#[test]
fn a_passport_this_build_wrote_reads_back_in_full() {
    let doc = serde_json::to_value(fully_populated_passport()).expect("serialises");
    assert!(left_out(doc).is_empty());
    assert!(left_out(newer_battery()).is_empty());
}

/// `null`, and an empty envelope field this build does not write, hold nothing.
/// An empty list in the product group data does: it can declare that there is
/// none.
#[test]
fn a_value_that_holds_nothing_is_not_left_out() {
    let mut doc = newer_battery();
    doc["fieldOfTheFuture"] = Value::Null;
    doc["componentRefs"] = json!([]);
    doc["disclosureSignatures"] = json!({});
    doc["productGroupData"]["fieldOfTheFuture"] = Value::Null;
    assert!(left_out(doc.clone()).is_empty());

    doc["fieldOfTheFuture"] = json!([]);
    doc["productGroupData"]["fieldOfTheFuture"] = json!([]);
    assert_eq!(
        left_out(doc),
        ["/fieldOfTheFuture", "/productGroupData/fieldOfTheFuture"]
    );
}

/// A component used to be stored as the bare reference. It is written back
/// inside `reference`, which moves it and loses nothing.
#[test]
fn a_bare_component_reference_is_not_left_out() {
    let full = serde_json::to_value(fully_populated_passport()).expect("serialises");
    let mut bare = full["componentRefs"][0]["reference"].clone();
    assert!(bare.is_object(), "the fixture holds a component: {full}");

    let mut doc = newer_battery();
    doc["componentRefs"] = json!([bare]);
    assert!(left_out(doc.clone()).is_empty());

    bare["fieldOfTheFuture"] = 1.into();
    doc["componentRefs"] = json!([bare]);
    assert_eq!(left_out(doc), ["/componentRefs/0/fieldOfTheFuture"]);
}

/// A lens renames and restructures on purpose. What it moved is not left out,
/// and a key it does not know still is.
#[test]
fn a_document_that_went_through_a_lens_is_compared_after_it() {
    let mut data: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/schema-compat/textile/v1.0.0.json"
    ))
    .expect("a frozen fixture is JSON");
    data["productGroup"] = "textile".into();
    let mut doc = serde_json::to_value(sample_passport()).expect("serialises");
    doc["productGroupData"] = data;
    doc["schemaVersion"] = "1.0.0".into();
    assert!(serde_json::from_value::<Passport>(doc.clone()).is_err());
    assert!(left_out(doc.clone()).is_empty());

    doc["productGroupData"]["fieldOfTheFuture"] = 1.into();
    assert_eq!(left_out(doc), ["/productGroupData/fieldOfTheFuture"]);
}

/// Product group data kept as `Unread` is written back as it was, so only the
/// envelope can lose something.
#[test]
fn unread_product_group_data_is_kept_and_the_envelope_is_still_compared() {
    let mut doc = newer_battery();
    doc["schemaVersion"] = crate::test_support::current_schema_version("battery").into();
    doc["productGroupData"]["productIdentifier"]["gtin"] = "09506000134351".into();
    let passport = read(doc.clone());
    assert!(
        matches!(
            passport.product_group_data,
            Some(ProductGroupData::Unread { .. })
        ),
        "{:?}",
        passport.product_group_data
    );
    assert!(passport.left_out.is_empty());

    doc["fieldOfTheFuture"] = 1.into();
    assert_eq!(left_out(doc), ["/fieldOfTheFuture"]);
}

/// Every envelope field, emptied one at a time: what this build then does not
/// write is known to be empty, so it never blocks a save. A field that starts to
/// be skipped when it is empty and is not in the list fails here.
#[test]
fn a_known_envelope_field_that_is_empty_is_never_left_out() {
    let doc = full_envelope();
    let mut fields = Vec::new();
    pointers(&doc, &mut String::new(), &mut fields);
    let mut omitted = std::collections::BTreeSet::new();
    for at in fields {
        let mut emptied = doc.clone();
        let value = emptied
            .pointer_mut(&at)
            .expect("a pointer into the document");
        *value = match value {
            Value::String(_) => json!(""),
            Value::Array(_) => json!([]),
            Value::Object(_) => json!({}),
            _ => continue,
        };
        let Ok(passport) =
            Passport::from_stored(emptied, &LensRegistry::new(), &ProductGroupCatalog::new())
        else {
            continue;
        };
        assert!(passport.left_out.is_empty(), "{:?}", passport.left_out);
        let written = serde_json::to_value(&passport).expect("serialises");
        if written.pointer(&at).is_none() {
            omitted.insert(at[1..].replace("/0", ""));
        }
    }
    for listed in NESTED_OMITTED_WHEN_EMPTY {
        assert!(omitted.contains(*listed), "{listed} is written when empty");
    }
}

/// An empty value under a key this build does not know, in every object of the
/// envelope: it is either written back or named.
#[test]
fn an_unknown_empty_member_is_named_at_any_depth() {
    let doc = full_envelope();
    let mut objects = Vec::new();
    pointers(&doc, &mut String::new(), &mut objects);
    objects.retain(|at| doc.pointer(at).is_some_and(Value::is_object));
    let mut named = Vec::new();
    for at in objects {
        for empty in [json!([]), json!({}), json!("")] {
            let mut newer = doc.clone();
            newer.pointer_mut(&at).expect("an object")["fieldOfTheFuture"] = empty;
            let Ok(passport) =
                Passport::from_stored(newer, &LensRegistry::new(), &ProductGroupCatalog::new())
            else {
                continue;
            };
            let member = format!("{at}/fieldOfTheFuture");
            let written = serde_json::to_value(&passport).expect("serialises");
            if written.pointer(&member).is_none() {
                assert_eq!(passport.left_out.pointers(), [member]);
                named.push(at.clone());
            }
        }
    }
    for at in [
        "/manufacturer",
        "/materials/0",
        "/componentRefs/0/reference",
        "/complianceResult/violations/0",
        "/facility",
    ] {
        assert!(
            named.iter().any(|n| n == at),
            "{at} was not tried: {named:?}"
        );
    }
}

/// Publishing signs what this build read, so it is refused, the first time and
/// again after a suspension.
#[test]
fn publishing_is_refused_and_names_everything_that_would_be_dropped() {
    let mut doc = newer_battery();
    doc["fieldOfTheFuture"] = 1.into();
    doc["co2ePerUnit"] = json!({"valueKg": 1.0, "systemBoundary": "ISO-99999"});

    let mut suspended = read(doc.clone());
    suspended.status = PassportStatus::Suspended;
    suspended.published_at = Some(chrono::Utc::now());
    assert!(matches!(
        suspended.transition_to(PassportStatus::Published),
        Err(DppError::LeftOut { .. })
    ));
    assert_eq!(suspended.status, PassportStatus::Suspended);

    let mut passport = read(doc);
    let error = passport
        .transition_to(PassportStatus::Published)
        .unwrap_err();
    let DppError::LeftOut { pointers } = &error else {
        panic!("got: {error:?}");
    };
    assert_eq!(
        pointers,
        &["/co2ePerUnit/systemBoundary", "/fieldOfTheFuture"]
    );
    let message = error.to_string();
    assert!(message.contains("/fieldOfTheFuture"), "{message}");
    assert!(message.contains("/co2ePerUnit/systemBoundary"), "{message}");
    assert_eq!(passport.status, PassportStatus::Draft);
}

/// A recall changes the status and nothing else, so an older build can carry it
/// out. The passport still says what it lost, for a store that writes it whole.
#[test]
fn a_passport_can_be_withdrawn_although_something_was_left_out() {
    let mut doc = newer_battery();
    doc["fieldOfTheFuture"] = 1.into();
    let mut withdrawn = 0;
    for from in PassportStatus::ALL {
        for to in PassportStatus::ALL {
            if *to == PassportStatus::Published || !from.can_transition_to(to) {
                continue;
            }
            let mut passport = read(doc.clone());
            passport.status = from.clone();
            passport
                .transition_to(to.clone())
                .unwrap_or_else(|error| panic!("{from} to {to}: {error}"));
            assert_eq!(passport.status, *to);
            assert!(passport.check_nothing_left_out().is_err());
            withdrawn += 1;
        }
    }
    assert_eq!(withdrawn, 7, "the state machine has another way out");
}

/// A newer schema version is no reason on its own: when every key and value
/// came through, saving the passport loses nothing.
#[test]
fn a_newer_version_read_in_full_can_be_saved() {
    read(newer_battery())
        .check_nothing_left_out()
        .expect("nothing was lost");
}

/// The list is a help for whoever reads the refusal, and a hostile document must not make it many
/// times its own size.
#[test]
fn a_hostile_document_does_not_make_the_list_grow_without_end() {
    let mut doc = newer_battery();
    for n in 0..1_000 {
        doc[format!("future{n:04}")] = 1.into();
    }
    let named = left_out(doc.clone());
    assert_eq!(named.len(), 100);
    assert_eq!(named.first().map(String::as_str), Some("/future0000"));

    // One long name above many unknown keys.
    let mut statement = json!({"held": "nothing"});
    for n in 0..5_000 {
        statement[format!("k{n}")] = "".into();
    }
    let mut doc = newer_battery();
    doc["personalData"] = json!({ "n".repeat(50_000): statement });
    let passport = read(doc);
    let text: usize = passport.left_out.pointers().iter().map(String::len).sum();
    assert!((1..=64 * 1024 + 50_100).contains(&text), "{text}");
    assert!(matches!(
        passport.check_nothing_left_out(),
        Err(DppError::LeftOut { .. })
    ));

    // One name longer than the whole list may be is still named.
    let mut doc = newer_battery();
    doc["n".repeat(100_000)] = 1.into();
    assert_eq!(left_out(doc).len(), 1);
}
