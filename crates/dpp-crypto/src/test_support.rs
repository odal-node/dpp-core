//! Shared `#[cfg(test)]`-only fixtures, used across module test suites.

use std::sync::LazyLock;

use crate::keystore::KeyStore;

/// The passphrase of every store the tests in this process write, new at each run. None is
/// spelled in a test: `scripts/no-written-secrets.sh` refuses one that is.
pub(crate) static PASSPHRASE: LazyLock<String> = LazyLock::new(new_passphrase);

/// Another passphrase than [`PASSPHRASE`], and than any other.
pub(crate) fn new_passphrase() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// The name every test path under the temp dir shares: `test-<label>-<v7 UUID>`.
fn unique_name(label: &str) -> String {
    format!("test-{label}-{}", uuid::Uuid::now_v7())
}

/// A unique path under the temp dir, named for `label` with a v7 UUID; a `.json` file.
pub(crate) fn temp_path(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("{}.json", unique_name(label)))
}

/// A unique directory path under the temp dir, named for `label` with a v7 UUID. The
/// directory is not created.
pub(crate) fn temp_dir(label: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(unique_name(label))
}

/// An empty [`KeyStore`] made at `path`, which is written at once, with no key.
pub(crate) fn create_empty_store(path: &std::path::Path) -> KeyStore {
    KeyStore::create(path, &PASSPHRASE).expect("create store")
}

/// A fresh [`KeyStore`] at a unique temp path, with one key already generated.
pub(crate) fn temp_store(label: &str, key_id: &str) -> KeyStore {
    let store = create_empty_store(&temp_path(label));
    store.generate_key(key_id).expect("generate key");
    store
}

/// A fresh Ed25519 key named `key_id`, for a helper that returns the key alone.
///
/// An in-memory store makes it. A file store's entries refuse once their store is dropped;
/// an in-memory store's keep signing, so the key outlives the store that made it.
pub(crate) fn memory_key(key_id: &str) -> crate::keystore::KeyEntry {
    use crate::keystore::{KeyBackend, MemoryKeyStore};
    MemoryKeyStore::new()
        .generate_key(key_id)
        .expect("generate key")
}
