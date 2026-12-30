//! Temporary stores the keystore tests open.

use std::path::PathBuf;

use super::super::store::KeyStore;
use crate::test_support::PASSPHRASE;

/// A unique temp-file path for a keystore under test.
pub(super) fn temp_path(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "test-keystore-{label}-{}.json",
        uuid::Uuid::now_v7()
    ))
}

pub(super) fn temp_store() -> KeyStore {
    KeyStore::create(temp_path("default"), &PASSPHRASE).expect("open key store")
}

/// A fresh [`KeyStore`] plus its backing path, for tests that need to read
/// back or reopen the store file. It is written under [`PASSPHRASE`].
pub(super) fn temp_store_at(label: &str) -> (KeyStore, PathBuf) {
    let path = temp_path(label);
    let store = KeyStore::create(&path, &PASSPHRASE).expect("open key store");
    (store, path)
}

/// Run `save` with every directory sync on this thread failing, as a sync after a rename
/// can: the save replaces the file, then returns the sync's error.
pub(super) fn with_failing_dir_sync<T>(save: impl FnOnce() -> T) -> T {
    super::super::store::FAIL_DIR_SYNC.set(true);
    let result = save();
    super::super::store::FAIL_DIR_SYNC.set(false);
    result
}
