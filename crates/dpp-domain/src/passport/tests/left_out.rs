//! What `Passport::from_stored` leaves out of a document, and the refusal to
//! save a passport that lost something.

use serde_json::{Value, json};

use super::super::Passport;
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
    doc["productGroupData"]["batteryChemistry"] = "sodium-ion".into();
    assert_eq!(left_out(doc), ["/productGroupData/batteryChemistry"]);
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

#[test]
fn a_transition_is_refused_and_names_everything_that_would_be_dropped() {
    let mut doc = newer_battery();
    doc["fieldOfTheFuture"] = 1.into();
    doc["productGroupData"]["batteryChemistry"] = "sodium-ion".into();
    let mut passport = read(doc);

    let error = passport.transition_to(PassportStatus::Retired).unwrap_err();
    let DppError::LeftOut { pointers } = &error else {
        panic!("got: {error:?}");
    };
    assert_eq!(
        pointers,
        &["/fieldOfTheFuture", "/productGroupData/batteryChemistry"]
    );
    let message = error.to_string();
    assert!(message.contains("/fieldOfTheFuture"), "{message}");
    assert!(
        message.contains("/productGroupData/batteryChemistry"),
        "{message}"
    );
    assert_eq!(passport.status, PassportStatus::Draft);
}

/// A newer schema version is no reason on its own: when every key and value
/// came through, saving the passport loses nothing.
#[test]
fn a_newer_version_read_in_full_can_be_saved() {
    let mut passport = read(newer_battery());
    passport.check_nothing_left_out().expect("nothing was lost");
    passport
        .transition_to(PassportStatus::Retired)
        .expect("a draft can be retired");
}
