//! The current key and the archived ones, asked for at once.

use anyhow::Result;

use super::super::{KeyBackend, KeyEntry, MemoryKeyStore, PublicKeyInfo};
use crate::jws::algorithm::KeyAlgorithm;

use super::backend::file_store;

/// A backend with the provided methods only, whose key is stolen and revoked while its
/// archive is read for the first time.
struct RevokedMeanwhile {
    store: MemoryKeyStore,
    done: std::sync::atomic::AtomicBool,
}

impl KeyBackend for RevokedMeanwhile {
    fn load_key(&self, key_id: &str) -> Result<KeyEntry> {
        self.store.load_key(key_id)
    }

    fn public_key(&self, key_id: &str) -> Option<PublicKeyInfo> {
        self.store.public_key(key_id)
    }

    fn archived_public_keys(&self, key_id: &str) -> Vec<PublicKeyInfo> {
        if !self.done.swap(true, std::sync::atomic::Ordering::SeqCst) {
            self.store.revoke_and_rotate(key_id).expect("a new key");
        }
        self.store.archived_public_keys(key_id)
    }

    fn list(&self) -> Result<Vec<(String, PublicKeyInfo)>> {
        self.store.list()
    }

    fn generate_key_with(&self, key_id: &str, algorithm: KeyAlgorithm) -> Result<KeyEntry> {
        self.store.generate_key_with(key_id, algorithm)
    }

    fn rotate(
        &self,
        key_id: &str,
        revoke_old: bool,
        algorithm: Option<KeyAlgorithm>,
    ) -> Result<KeyEntry> {
        self.store.rotate(key_id, revoke_old, algorithm)
    }
}

/// The two answers belong to one moment, also in a backend that cannot give both at once.
#[test]
fn a_rotation_between_two_reads_is_noticed() {
    let store = MemoryKeyStore::new();
    let stolen = store.generate_key("k").expect("a key").public_key();
    let backend = RevokedMeanwhile {
        store,
        done: std::sync::atomic::AtomicBool::new(false),
    };
    let (current, archived) = backend.public_keys("k").expect("a key");
    assert_eq!(archived, [PublicKeyInfo::new(&stolen, true)]);
    assert_eq!(Some(&current), backend.public_key("k").as_ref());
    assert!(!current.revoked && current != PublicKeyInfo::new(&stolen, false));
    assert_eq!(backend.public_keys("nobody"), None);
}

/// Every backend gives the same answer to the one question as to the two.
#[test]
fn both_stores_answer_for_the_current_and_the_archived_keys_at_once() {
    let (_dir, file) = file_store();
    let memory = MemoryKeyStore::new();
    for backend in [&file as &dyn KeyBackend, &memory] {
        assert_eq!(backend.public_keys("k"), None);
        backend.generate_key("k").expect("a key");
        backend.rotate_key("k").expect("a new key");
        backend.revoke_and_rotate("k").expect("a new key");
        let (current, archived) = backend.public_keys("k").expect("a key");
        assert_eq!(Some(current), backend.public_key("k"));
        assert_eq!(archived, backend.archived_public_keys("k"));
        assert_eq!(
            archived.iter().map(|k| k.revoked).collect::<Vec<_>>(),
            [false, true]
        );
    }
}
