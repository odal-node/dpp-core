//! Behaviour of the in-memory back-up copy against the port contract.

use super::super::stub::InMemoryBackup;
use super::super::*;
use crate::error::DppError;
use crate::passport::*;
use crate::product_group::{CarbonFootprint, RepairabilityScore};
use crate::status::PassportStatus;
use chrono::Utc;

/// The port says a copy of a passport that was not read in full is an incomplete copy. A
/// host that tests against this one learns it here and not from its provider.
#[tokio::test]
async fn a_passport_that_was_not_read_in_full_is_not_copied() {
    let mut doc = serde_json::to_value(make_test_passport()).expect("a passport is JSON");
    let passport: Passport = serde_json::from_value(doc.clone()).expect("reads");
    doc["fieldOfTheFuture"] = 1.into();
    let read_in_part = Passport::from_stored(
        doc,
        &crate::schemas::lens::LensRegistry::new(),
        &crate::catalog::ProductGroupCatalog::new(),
    )
    .expect("reads");

    let backup = InMemoryBackup::new();
    let refused = backup.store(&read_in_part, 10).await;
    assert!(matches!(refused, Err(DppError::LeftOut { .. })));
    assert!(backup.retrieve(passport.id).await.unwrap().is_none());

    let receipt = backup.store(&passport, 10).await.expect("a whole passport");
    let refused = backup.update(&read_in_part).await;
    assert!(matches!(refused, Err(DppError::LeftOut { .. })));
    let kept = backup.verify(passport.id, &receipt.content_hash).await;
    assert!(kept.expect("the first copy").integrity_ok);
}

fn make_test_passport() -> Passport {
    Passport {
        product_name: "Test Textile".into(),
        manufacturer: ManufacturerInfo {
            name: "Test Brand".into(),
            address: "Berlin, DE".into(),
            country: None,
            did_web_url: Some("https://test.example.com/.well-known/did.json".into()),
            registered_trade_mark: None,
            identifier: None,
            registered_trade_name: None,
            electronic_address: None,
            website: None,
            email: None,
            telephone: None,
        },
        co2e_per_unit: Some(CarbonFootprint::from_kg(3.5)),
        repairability_score: Some(RepairabilityScore::from_scalar(7.0)),
        status: PassportStatus::Published,
        jws_signature: Some("eyJ0eXAiOiJKV1QifQ.test.signature".into()),
        published_at: Some(Utc::now()),
        placed_on_market_date: None,
        retention_locked: true,
        ..crate::test_support::sample_passport()
    }
}

#[tokio::test]
async fn backup_and_retrieve() {
    let backup = InMemoryBackup::new();
    let passport = make_test_passport();
    let receipt = backup.store(&passport, 10).await.unwrap();
    assert!(!receipt.content_hash.is_empty());
    assert!(receipt.backup_id.starts_with("BACKUP-"));

    let retrieved = backup.retrieve(passport.id).await.unwrap();
    assert!(retrieved.is_some());
    assert_eq!(retrieved.unwrap().id, passport.id);
}

#[tokio::test]
async fn verify_integrity_ok() {
    let backup = InMemoryBackup::new();
    let passport = make_test_passport();
    let receipt = backup.store(&passport, 10).await.unwrap();

    let verification = backup
        .verify(passport.id, &receipt.content_hash)
        .await
        .unwrap();
    assert!(verification.integrity_ok);
    assert!(verification.accessible);
    assert_eq!(verification.status, BackupStatus::Active);
}

#[tokio::test]
async fn verify_integrity_mismatch() {
    let backup = InMemoryBackup::new();
    let passport = make_test_passport();
    backup.store(&passport, 10).await.unwrap();

    let verification = backup.verify(passport.id, "bad-hash").await.unwrap();
    assert!(!verification.integrity_ok);
}

#[tokio::test]
async fn update_changes_hash() {
    let backup = InMemoryBackup::new();
    let mut passport = make_test_passport();
    let receipt1 = backup.store(&passport, 10).await.unwrap();

    passport.product_name = "Updated Textile".into();
    let receipt2 = backup.update(&passport).await.unwrap();
    assert_ne!(receipt1.content_hash, receipt2.content_hash);
}

#[tokio::test]
async fn retrieve_nonexistent_returns_none() {
    let backup = InMemoryBackup::new();
    let result = backup.retrieve(PassportId::new()).await.unwrap();
    assert!(result.is_none());
}

/// The receipt says how long the copy is kept, counted in years of 365 days from now.
#[tokio::test]
async fn a_copy_is_kept_for_the_years_it_was_given_for() {
    let receipt = InMemoryBackup::new()
        .store(&make_test_passport(), 10)
        .await
        .expect("stored");
    let kept_for = receipt.retention_until - Utc::now();
    assert!(kept_for <= chrono::Duration::days(3650), "{kept_for}");
    assert!(kept_for > chrono::Duration::days(3649), "{kept_for}");
}
