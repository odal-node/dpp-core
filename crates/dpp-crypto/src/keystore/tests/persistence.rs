//! A store written to disk and read back.

use rand::RngExt;

use super::super::store::{KeyRecord, KeyStore, default_algorithm};
use super::common::*;
use crate::keystore::KeyStoreTooOld;
use crate::test_support::PASSPHRASE;

#[test]
fn generate_then_load_roundtrip() {
    let store = temp_store();
    let generated = store.generate_key("issuer-1").expect("generate key");
    let loaded = store.load_key("issuer-1").expect("load key");
    assert_eq!(generated.fingerprint, loaded.fingerprint);
    assert_eq!(generated.public_key(), loaded.public_key());
}

#[test]
fn stored_bytes_differ_from_plaintext() {
    let (store, path) = temp_store_at("enc");
    let key = store.generate_key("issuer-enc").expect("generate");

    let raw_file = std::fs::read_to_string(&path).expect("read file");
    let plaintext_hex = hex::encode(key.secret_for_test().as_slice());
    assert!(
        !raw_file.contains(&plaintext_hex),
        "plaintext key bytes must not appear in the store file"
    );
}

#[test]
fn store_file_contains_argon2id_kdf_marker() {
    let (store, path) = temp_store_at("kdf");
    store.generate_key("issuer-kdf").expect("generate");

    let raw_file = std::fs::read_to_string(&path).expect("read file");
    assert!(
        raw_file.contains("argon2id"),
        "store file must contain argon2id KDF marker"
    );
    assert!(
        raw_file.contains("salt"),
        "store file must contain salt field"
    );
}

#[test]
fn reopen_store_from_disk_with_argon2id() {
    let (store, path) = temp_store_at("reopen");
    let generated = store.generate_key("issuer-reopen").expect("generate");
    drop(store);

    // Re-open from disk.
    let store2 = KeyStore::open(&path, &PASSPHRASE).expect("reopen");
    let loaded = store2.load_key("issuer-reopen").expect("load");
    assert_eq!(generated.fingerprint, loaded.fingerprint);
}

/// A record that no key opens, for a file whose reading never gets that far.
fn unreadable_record(nonce_len: usize) -> KeyRecord {
    KeyRecord {
        encrypted_signing_key: vec![0u8; 48],
        nonce: vec![0u8; nonce_len],
        fingerprint: "deadbeef".to_owned(),
        verifying_key_hex: format!("{:064x}", 0),
        revoked: false,
        algorithm: default_algorithm(),
    }
}

/// The oldest stores come in two shapes, a bare map of records and the same map in an
/// envelope that names no key derivation. In a bare map a key can have the name of an
/// envelope's field. Each is refused by both doors, with the way out, and left as it is.
#[test]
fn a_store_that_does_not_name_argon2id_is_refused_by_both_doors() {
    let record = unreadable_record(12);
    for (shape, content) in [
        ("bare", serde_json::json!({ "old-key": record })),
        ("bare-kdf", serde_json::json!({ "kdf": record })),
        ("bare-keys", serde_json::json!({ "keys": record })),
        (
            "envelope",
            serde_json::json!({ "keys": { "old-key": record } }),
        ),
        (
            "other-kdf",
            serde_json::json!({ "kdf": "sha256", "salt": "AA", "keys": { "old-key": record } }),
        ),
    ] {
        let path = temp_path(&format!("no-argon2id-{shape}"));
        let content = content.to_string();
        std::fs::write(&path, &content).expect("write");
        for opened in [
            KeyStore::open(&path, &PASSPHRASE),
            KeyStore::open_and_migrate(&path, &PASSPHRASE),
        ] {
            // `expect_err` would need `KeyStore: Debug`, and it deliberately has none —
            // the struct holds a passphrase-derived cipher.
            let Err(refused) = opened else {
                panic!("{shape} opened");
            };
            let refusal = refused
                .downcast_ref::<KeyStoreTooOld>()
                .unwrap_or_else(|| panic!("{shape}: refused as something else: {refused:#}"));
            assert_eq!(refusal.path.file_name(), path.file_name());
            let message = refused.to_string();
            assert!(message.contains("does not name Argon2id"), "{message}");
            assert!(message.contains("dpp-crypto 0.26"), "{message}");
        }
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            content,
            "{shape} was changed"
        );
    }
}

/// A current store cannot be made to look like one of the oldest: without its key
/// derivation it is refused, and not read under a weaker one.
#[test]
fn a_store_whose_key_derivation_was_removed_is_refused() {
    let (store, path) = temp_store_at("stripped-kdf");
    store.generate_key("issuer").expect("generate");
    drop(store);
    let mut file: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).expect("read")).expect("JSON");
    file["kdf"] = serde_json::Value::Null;
    std::fs::write(&path, file.to_string()).expect("write");

    let Err(refused) = KeyStore::open_and_migrate(&path, &PASSPHRASE) else {
        panic!("a store with no key derivation opened");
    };
    assert!(refused.is::<KeyStoreTooOld>(), "{refused:#}");
}

#[test]
fn malformed_nonce_returns_error_not_panic() {
    // A store from before the integrity tag, whose record carries a truncated nonce.
    // Opening must succeed; loading must return an error rather than panicking on the
    // 12-byte nonce check.
    let path = temp_path("badnonce");
    let salt: [u8; 16] = crate::os_rng().random();
    let file = serde_json::json!({
        "kdf": "argon2id",
        "salt": base64::Engine::encode(&base64::engine::general_purpose::STANDARD, salt),
        "keys": { "bad-key": unreadable_record(11) },
    });
    std::fs::write(&path, file.to_string()).expect("write");

    // The migration itself fails on the malformed record, so the check is on the
    // permissive open that precedes it.
    let store = KeyStore::open_permissively(&path, &PASSPHRASE).expect("open the older store");
    assert!(
        store.load_key("bad-key").is_err(),
        "malformed nonce must return Err, not panic"
    );
}
