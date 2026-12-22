//! Editing a passport that a newer build wrote, through the port's defaults.

use super::super::port::*;
use super::common::{InMemoryRepo, identified_passport};

use crate::catalog::ProductGroupCatalog;
use crate::error::DppError;
use crate::passport::Passport;
use crate::schemas::lens::LensRegistry;

/// A stored passport at a schema version this build does not hold, read back.
fn read_from_a_newer_build(edit: impl FnOnce(&mut serde_json::Value)) -> Passport {
    let mut doc = serde_json::to_value(Passport {
        schema_version: "2.99.0".into(),
        ..identified_passport("Original")
    })
    .expect("serialises");
    edit(&mut doc);
    Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect("a newer document still reads")
}

/// Before the check, this patch was accepted, both keys were gone from the
/// store, and nothing said so.
#[tokio::test]
async fn a_patch_that_would_drop_newer_fields_is_refused_and_names_them() {
    let repo = InMemoryRepo::default();
    let read = read_from_a_newer_build(|doc| {
        doc["envelopeFieldOfTheFuture"] = "evidence".into();
        doc["productGroupData"]["fieldOfTheFuture"] = "evidence".into();
    });
    let id = read.id;
    repo.create(read).await.unwrap();

    let error = repo
        .patch_fields(id, serde_json::json!({ "productName": "Renamed" }))
        .await
        .unwrap_err();
    let DppError::LeftOut { pointers } = &error else {
        panic!("got: {error:?}");
    };
    assert_eq!(
        pointers,
        &[
            "/envelopeFieldOfTheFuture",
            "/productGroupData/fieldOfTheFuture"
        ]
    );

    // It can still be read and shown, and nothing about it changed.
    let stored = repo.find_by_id(id).await.unwrap().unwrap();
    assert_eq!(stored.product_name, "Original");
}

#[tokio::test]
async fn a_patch_of_a_newer_passport_read_in_full_is_saved() {
    let repo = InMemoryRepo::default();
    let read = read_from_a_newer_build(|_| {});
    let id = read.id;
    repo.create(read).await.unwrap();

    let patched = repo
        .patch_fields(id, serde_json::json!({ "productName": "Renamed" }))
        .await
        .unwrap();
    assert_eq!(patched.product_name, "Renamed");
    assert_eq!(patched.schema_version, "2.99.0");
}
