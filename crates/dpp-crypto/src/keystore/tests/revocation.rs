//! An entry signs only while its store still publishes its key: a revocation reaches the
//! entries a store handed out before it, a key the store replaced refuses, and an entry of
//! a file store refuses once that store is dropped.
//!
//! Each scenario takes a `Box<dyn KeyBackend>`, so the file store and the in-memory store
//! are held to the same rule. The scenarios that need the file store's own methods, or its
//! file, run against it alone.

use super::super::{
    KeyBackend, KeyEntry, KeyRemoved, KeyRevoked, KeySigner, KeyStore, KeyStoreClosed,
    MemoryKeyStore, SignError,
};
use super::common::{temp_store, temp_store_at, with_failing_dir_sync};
use crate::jws::algorithm::KeyAlgorithm;
use crate::jws::public_key::PublicKey;

/// Every backend that shares a revocation with its entries, each in its own store.
fn every_store() -> Vec<(&'static str, Box<dyn KeyBackend>)> {
    vec![
        ("file store", Box::new(temp_store())),
        ("memory store", Box::new(MemoryKeyStore::new())),
    ]
}

fn revoked(entry: &KeyEntry) -> Result<Vec<u8>, SignError> {
    Err(SignError::Revoked(KeyRevoked {
        fingerprint: entry.fingerprint.clone(),
    }))
}

fn removed(entry: &KeyEntry) -> Result<Vec<u8>, SignError> {
    Err(SignError::Removed(KeyRemoved {
        fingerprint: entry.fingerprint.clone(),
    }))
}

fn closed(entry: &KeyEntry) -> Result<Vec<u8>, SignError> {
    Err(SignError::StoreClosed(KeyStoreClosed {
        fingerprint: entry.fingerprint.clone(),
    }))
}

#[test]
fn an_entry_loaded_before_a_revocation_refuses_afterwards() {
    for (name, store) in every_store() {
        let generated = store.generate_key("iss").expect("generate");
        let loaded = store.load_key("iss").expect("load");
        let also_loaded = store.load_key("iss").expect("load again");
        assert!(loaded.sign(b"before").is_ok(), "{name}");
        assert!(!loaded.is_revoked(), "{name}");

        let successor = store.revoke_and_rotate("iss").expect("revoke and rotate");

        for entry in [&generated, &loaded, &also_loaded] {
            assert!(entry.is_revoked(), "{name}");
            assert_eq!(entry.sign(b"after"), revoked(entry), "{name}");
        }
        // An entry loaded after the revocation is for the new current key, which signs.
        assert_ne!(successor.fingerprint, loaded.fingerprint, "{name}");
        assert!(!successor.is_revoked(), "{name}");
        assert!(successor.sign(b"after").is_ok(), "{name}");
        let current = store.load_key("iss").expect("load the new key");
        assert_eq!(current.fingerprint, successor.fingerprint, "{name}");
        assert!(current.sign(b"after").is_ok(), "{name}");
    }
}

#[test]
fn every_entry_for_the_revoked_key_refuses_whichever_way_it_was_made() {
    for (name, store) in every_store() {
        // A rotation's return value is an entry of the key it installed, and revoking that
        // key later reaches it.
        let rotated = store.rotate_key("iss").expect("rotate");
        assert!(rotated.sign(b"before").is_ok(), "{name}");
        store.revoke_and_rotate("iss").expect("revoke and rotate");
        assert!(rotated.is_revoked(), "{name}");
        assert_eq!(rotated.sign(b"after"), revoked(&rotated), "{name}");
    }
}

#[test]
fn archived_entries_of_the_compromised_key_refuse_too() {
    let store = temp_store();
    store.generate_key("iss").expect("generate");
    // An earlier archive holds the same key material as the current key.
    store.archive_key("iss").expect("archive");
    let before = store.load_archived_keys("iss");
    assert_eq!(before.len(), 1);
    assert!(before[0].sign(b"before").is_ok());

    store.revoke_and_rotate("iss").expect("revoke and rotate");

    assert!(before[0].is_revoked());
    assert_eq!(before[0].sign(b"after"), revoked(&before[0]));
    let after = store.load_archived_keys("iss");
    assert_eq!(after.len(), 2, "the earlier archive and the rotation's");
    for entry in &after {
        assert_eq!(entry.fingerprint, before[0].fingerprint);
        assert_eq!(entry.sign(b"after"), revoked(entry));
    }
}

#[test]
fn a_hygiene_rotation_leaves_an_entry_loaded_before_it_signing() {
    for (name, store) in every_store() {
        let loaded = store.generate_key("iss").expect("generate");
        let rotated = store.rotate_key("iss").expect("rotate");
        let to_other_algorithm = store
            .rotate_key_to("iss", KeyAlgorithm::EcdsaP256)
            .expect("rotate to P-256");

        for entry in [&loaded, &rotated, &to_other_algorithm] {
            assert!(!entry.is_revoked(), "{name}");
            assert!(entry.sign(b"still valid").is_ok(), "{name}");
        }
    }
}

#[test]
fn a_generation_over_a_key_with_no_archive_removes_it_for_the_entries_loaded_before() {
    for (name, store) in every_store() {
        let before = store.generate_key("iss").expect("generate");
        let loaded = store.load_key("iss").expect("load");
        assert!(loaded.sign(b"before").is_ok(), "{name}");

        let replacement = store.generate_key("iss").expect("generate over it");

        for entry in [&before, &loaded] {
            assert!(!entry.is_revoked(), "{name}: replaced is not revoked");
            assert_eq!(entry.sign(b"after"), removed(entry), "{name}");
        }
        assert!(replacement.sign(b"after").is_ok(), "{name}");
        assert!(store.load_key("iss").expect("load").sign(b"after").is_ok());
    }
}

/// A store lets go of a key's cell once the key is no longer live, so a key replaced
/// again and again leaves no trail of cells behind. An entry that holds a cell let go of
/// still refuses, and a revoked key loaded again is revoked.
#[test]
fn a_store_keeps_a_cell_only_for_each_live_key() {
    let store = temp_store();
    let first = store.generate_key("iss").expect("generate");
    for _ in 0..10 {
        store.generate_key("iss").expect("replace");
    }
    assert_eq!(store.revocations.len(), 1, "the current key's cell alone");
    assert_eq!(first.sign(b"message"), removed(&first));

    let compromised = store.load_key("iss").expect("load");
    store.revoke_and_rotate("iss").expect("revoke and rotate");
    assert_eq!(store.revocations.len(), 1, "the successor's cell alone");
    assert_eq!(compromised.sign(b"message"), revoked(&compromised));

    let archived = store
        .load_archived_keys("iss")
        .pop()
        .expect("the revoked key is archived");
    assert_eq!(archived.fingerprint, compromised.fingerprint);
    assert_eq!(archived.sign(b"message"), revoked(&archived));
}

#[test]
fn an_archived_copy_keeps_a_replaced_key_published_and_its_entries_signing() {
    for (name, store) in every_store() {
        let old = store.generate_key("iss").expect("generate");
        // A rotation archives the key it retires, unrevoked.
        let current = store.rotate_key("iss").expect("rotate");
        // Replacing the current key leaves no archive of it. The first key is still archived.
        store.generate_key("iss").expect("generate over it");

        assert!(old.sign(b"archived").is_ok(), "{name}");
        assert_eq!(current.sign(b"replaced"), removed(&current), "{name}");
    }
}

#[test]
fn archiving_a_key_before_replacing_it_keeps_its_entries_signing() {
    let store = temp_store();
    let before = store.generate_key("iss").expect("generate");
    let loaded = store.load_key("iss").expect("load");
    store.archive_key("iss").expect("archive");

    store.generate_key("iss").expect("generate over it");

    for entry in [&before, &loaded] {
        assert!(entry.sign(b"archived").is_ok());
    }
}

/// Unix only: Windows will not rename a directory that holds an open file, and the store
/// holds its lock file open.
#[cfg(unix)]
#[test]
fn a_revocation_whose_save_fails_leaves_an_entry_loaded_before_it_signing() {
    let dir = crate::test_support::temp_dir("keystore-revoke-unsaved");
    std::fs::create_dir_all(&dir).expect("create the store's directory");
    let store = crate::test_support::create_empty_store(&dir.join("keys.json"));
    store.generate_key("iss").expect("generate");
    let loaded = store.load_key("iss").expect("load");

    // A save writes a temp file beside the store, so every save fails while the directory
    // is elsewhere, whatever this process is allowed to write.
    let aside = dir.with_extension("aside");
    std::fs::rename(&dir, &aside).expect("move the store's directory aside");
    let attempt = store.revoke_and_rotate("iss");
    std::fs::rename(&aside, &dir).expect("move the store's directory back");

    assert!(attempt.is_err(), "a revocation whose save fails must fail");
    assert!(!loaded.is_revoked());
    assert!(
        loaded.sign(b"message").is_ok(),
        "the file still has the key unrevoked, and so does the entry"
    );

    // The failure left nothing behind: the same revocation, saved, reaches the entry.
    store.revoke_and_rotate("iss").expect("revoke and rotate");
    assert!(loaded.is_revoked());
    assert_eq!(loaded.sign(b"message"), revoked(&loaded));
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A revocation whose rename has replaced the file, and whose directory sync then fails,
/// returns that error. The file has the key revoked, so the store takes the revocation as
/// well: an entry loaded before it refuses, and the next save keeps it rather than writing
/// the key back unrevoked.
#[test]
fn a_revocation_whose_directory_sync_fails_still_reaches_an_entry_loaded_before_it() {
    let (store, path) = temp_store_at("revocation-sync-fails", "test-passphrase");
    store.generate_key("iss").expect("generate");
    let loaded = store.load_key("iss").expect("load");

    let Err(error) = with_failing_dir_sync(|| store.revoke_and_rotate("iss")) else {
        panic!("a save that could not be made durable must return its error");
    };
    assert!(
        format!("{error:#}").contains("was replaced, but its directory could not be synced"),
        "{error:#}"
    );
    assert!(loaded.is_revoked());
    assert_eq!(loaded.sign(b"message"), revoked(&loaded));
    let successor = store.load_key("iss").expect("the successor is current");
    assert_ne!(successor.fingerprint, loaded.fingerprint);

    store.generate_key("other").expect("a later save");
    drop(store);
    let reopened = KeyStore::open(&path, "test-passphrase").expect("reopen");
    assert_eq!(
        reopened.load_key("iss").expect("load").fingerprint,
        successor.fingerprint
    );
    let archived = reopened
        .load_archived_keys("iss")
        .pop()
        .expect("the revoked key is archived");
    assert_eq!(archived.fingerprint, loaded.fingerprint);
    assert_eq!(archived.sign(b"message"), revoked(&archived));
}

#[test]
fn an_entry_refuses_once_its_file_store_is_dropped() {
    let store = temp_store();
    let generated = store.generate_key("iss").expect("generate");
    let loaded = store.load_key("iss").expect("load");
    let rotated = store.rotate_key("iss").expect("rotate");
    assert!(loaded.sign(b"open").is_ok());

    drop(store);

    for entry in [&generated, &loaded, &rotated] {
        assert!(!entry.is_revoked(), "it is not revoked");
        assert_eq!(entry.sign(b"closed"), closed(entry));
    }
}

#[test]
fn an_entry_of_a_revoked_key_still_refuses_as_revoked_once_its_file_store_is_dropped() {
    let store = temp_store();
    let compromised = store.generate_key("iss").expect("generate");
    let successor = store.revoke_and_rotate("iss").expect("revoke and rotate");

    drop(store);

    assert!(compromised.is_revoked());
    assert_eq!(compromised.sign(b"closed"), revoked(&compromised));
    assert_eq!(successor.sign(b"closed"), closed(&successor));
}

/// No other handle can reach the keys of a dropped in-memory store, so nothing can change
/// them, and its entries keep the state they had: a live key signs on, and a revoked or a
/// replaced one still refuses.
#[test]
fn an_in_memory_stores_entries_keep_their_state_once_it_is_dropped() {
    let store = MemoryKeyStore::new();
    let compromised = store.generate_key("revoked").expect("generate");
    store
        .revoke_and_rotate("revoked")
        .expect("revoke and rotate");
    let replaced = store.generate_key("replaced").expect("generate");
    store.generate_key("replaced").expect("replace");
    let live = store.generate_key("live").expect("generate");
    let rotated_out = store.load_key("live").expect("load");
    store.rotate_key("live").expect("rotate");

    drop(store);

    assert!(live.sign(b"after the drop").is_ok());
    assert!(rotated_out.sign(b"after the drop").is_ok());
    assert_eq!(compromised.sign(b"after the drop"), revoked(&compromised));
    assert_eq!(replaced.sign(b"after the drop"), removed(&replaced));
}

#[test]
fn an_entry_whose_store_is_gone_does_not_see_a_revocation_another_handle_makes() {
    let (store, path) = temp_store_at("revocation-reopen", "test-passphrase");
    store.generate_key("iss").expect("generate");
    let loaded = store.load_key("iss").expect("load");
    drop(store);

    // The lock is free, so another handle can revoke the key. The entry cannot know, and
    // so it refuses to sign.
    let reopened = KeyStore::open(&path, "test-passphrase").expect("reopen");
    reopened
        .revoke_and_rotate("iss")
        .expect("revoke and rotate");
    assert_eq!(loaded.sign(b"message"), closed(&loaded));

    // The reopened handle makes its own entries, which follow it.
    let fresh = reopened
        .load_archived_keys("iss")
        .pop()
        .expect("the revoked key is archived");
    assert_eq!(fresh.fingerprint, loaded.fingerprint);
    assert_eq!(fresh.sign(b"message"), revoked(&fresh));
}

/// A key signer that is not behind any store.
struct Holding(PublicKey);

impl KeySigner for Holding {
    fn algorithm(&self) -> KeyAlgorithm {
        self.0.algorithm()
    }
    fn public_key(&self) -> PublicKey {
        self.0.clone()
    }
    fn sign(&self, _message: &[u8]) -> Result<Vec<u8>, SignError> {
        Ok(vec![0; 64])
    }
}

#[test]
fn an_entry_that_belongs_to_no_store_is_not_affected_by_a_store_dropping() {
    let jwk: serde_json::Value = serde_json::from_str(include_str!(
        "../../jws/fixtures/w3c-vc-jose-cose/vm-ed25519.json"
    ))
    .expect("a verification method");
    let from_jwk = KeyEntry::from_private_jwk(&jwk["secretKeyJwk"]).expect("a private key");

    let public = from_jwk.public_key();
    let behind_a_signer = KeyEntry::from_signer(Box::new(Holding(public.clone())), false);
    let revoked_behind_a_signer = KeyEntry::from_signer(Box::new(Holding(public)), true);

    // Stores that make and revoke keys of their own, and are dropped.
    for (_, store) in every_store() {
        store.generate_key("iss").expect("generate");
        store.revoke_and_rotate("iss").expect("revoke and rotate");
        drop(store);
    }

    assert!(!from_jwk.is_revoked());
    assert!(from_jwk.sign(b"message").is_ok());
    assert!(!behind_a_signer.is_revoked());
    assert!(behind_a_signer.sign(b"message").is_ok());
    assert!(revoked_behind_a_signer.is_revoked());
    assert_eq!(
        revoked_behind_a_signer.sign(b"message"),
        revoked(&revoked_behind_a_signer)
    );
}

#[test]
fn the_closed_error_names_the_key_and_the_remedy() {
    let store = temp_store();
    let entry = store.generate_key("iss").expect("generate");
    drop(store);

    let Err(SignError::StoreClosed(refusal)) = entry.sign(b"message") else {
        panic!("the entry should refuse because its store is closed");
    };
    assert_eq!(refusal.fingerprint, entry.fingerprint);
    let message = refusal.to_string();
    assert!(message.contains(&entry.fingerprint), "{message}");
    assert!(message.contains("closed"), "{message}");
    assert!(message.contains("load the key again"), "{message}");
}

/// One key can be held by two records. Only when every one of them is revoked does an entry
/// for it stop signing.
#[test]
fn a_key_is_revoked_once_every_record_that_holds_it_is() {
    use super::super::revocation::{KeyState, RevocationRegistry};

    for records in [
        [("print", true), ("print", false)],
        [("print", false), ("print", true)],
    ] {
        let registry = RevocationRegistry::keeping();
        let cell = registry.cell("print", false);
        registry.reconcile(records);
        assert_eq!(cell.state(), KeyState::Live, "{records:?}");
        registry.reconcile([("print", true), ("print", true)]);
        assert_eq!(cell.state(), KeyState::Revoked);
    }
}
