//! A save that fails leaves the handle as the file has it: as it was, when the save failed
//! before its rename, and as the save wrote it, when only the directory sync after the
//! rename failed.

use super::common::{temp_store_at, with_failing_dir_sync};
use crate::jws::algorithm::KeyAlgorithm;
use crate::keystore::KeyStore;

/// Each save writes a temp file beside the store and renames it over the store, so every
/// save fails while the store's directory is moved aside. Unix only: Windows will not rename
/// a directory that holds an open file, and the store holds its lock file open.
#[cfg(unix)]
#[test]
fn a_failed_save_leaves_the_handle_and_the_file_as_they_were() {
    let dir = crate::test_support::temp_dir("keystore-unsaved");
    std::fs::create_dir_all(&dir).expect("create the store's directory");
    let path = dir.join("keys.json");
    let store = KeyStore::create(&path, "test-passphrase").expect("open");
    let before = store.generate_key("issuer").expect("generate");

    let aside = dir.with_extension("aside");
    std::fs::rename(&dir, &aside).expect("move the store's directory aside");
    let rotated = store.rotate_key_to("issuer", KeyAlgorithm::EcdsaP256);
    let generated = store.generate_key_with("other", KeyAlgorithm::EcdsaP256);
    std::fs::rename(&aside, &dir).expect("move the store's directory back");

    assert!(rotated.is_err(), "a rotation whose save fails must fail");
    assert!(
        generated.is_err(),
        "a generation whose save fails must fail"
    );
    let held = store
        .load_key("issuer")
        .expect("the handle still holds its key");
    assert_eq!(held.fingerprint, before.fingerprint);
    assert_eq!(held.algorithm(), KeyAlgorithm::Ed25519);
    assert!(
        !store.has_key("other"),
        "a key that was not saved is not held"
    );
    assert!(
        store.archived_public_keys("issuer").is_empty(),
        "nor is an archive that was not saved"
    );

    // One handle per file: the first has to go before the file is opened again.
    drop(store);
    let reopened = KeyStore::open(&path, "test-passphrase").expect("reopen");
    assert_eq!(
        reopened.load_key("issuer").expect("load").fingerprint,
        before.fingerprint
    );
    assert!(!reopened.has_key("other"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A save whose rename has replaced the file, and whose directory sync then fails, returns
/// that error with the handle holding what the file holds, so the next save keeps the key.
#[test]
fn a_save_whose_directory_sync_fails_leaves_the_handle_as_the_file_is() {
    let (store, path) = temp_store_at("persist-sync-fails", "test-passphrase");
    store.generate_key("issuer").expect("generate");

    let generated =
        with_failing_dir_sync(|| store.generate_key_with("other", KeyAlgorithm::EcdsaP256));
    assert!(
        generated.is_err(),
        "a save that is not durable returns its error"
    );
    let held = store
        .load_key("other")
        .expect("the file has the key, and so does the handle");
    assert_eq!(held.algorithm(), KeyAlgorithm::EcdsaP256);

    store.archive_key("issuer").expect("a later save");
    drop(store);
    let reopened = KeyStore::open(&path, "test-passphrase").expect("reopen");
    assert_eq!(
        reopened.load_key("other").expect("load").fingerprint,
        held.fingerprint
    );
}
