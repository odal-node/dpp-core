//! Every save writes the store readable and writable by its owner alone, and never
//! through a link at its temp path. Unix only, since the mode is a Unix permission.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::keystore::KeyStore;

const PASSPHRASE: &str = "test-passphrase";

/// A new directory for one test's store, so its temp file is its own.
fn store_dir(label: &str) -> PathBuf {
    let dir = crate::test_support::temp_dir(label);
    std::fs::create_dir_all(&dir).expect("make the directory");
    dir
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path)
        .expect("the file")
        .permissions()
        .mode()
        & 0o777
}

fn set_mode(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("set the mode");
}

/// The temp file a save of the store at `store` writes, named as a save names it.
fn temp_of(store: &Path) -> PathBuf {
    let name = store
        .file_name()
        .and_then(|n| n.to_str())
        .expect("a file name");
    store.with_file_name(format!(".{name}.tmp.{}", std::process::id()))
}

#[test]
fn a_store_is_written_owner_only_and_a_wider_mode_is_narrowed_by_the_next_save() {
    let dir = store_dir("owner-only");
    let path = dir.join("keys.json");
    let store = KeyStore::create(&path, PASSPHRASE).expect("create");
    assert_eq!(mode(&path), 0o600, "as made");
    store.generate_key("issuer").expect("generate");
    assert_eq!(mode(&path), 0o600, "after a save");

    // A store an earlier build wrote with the process's default mode.
    set_mode(&path, 0o644);
    store.generate_key("other").expect("generate");
    assert_eq!(mode(&path), 0o600, "the next save narrows it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A temp file a crashed save left keeps the mode it was made with if it is opened in
/// place, so it is removed and made new.
#[test]
fn a_temp_file_a_crashed_save_left_is_replaced_and_not_reused() {
    let dir = store_dir("owner-only-stale");
    let path = dir.join("keys.json");
    let store = KeyStore::create(&path, PASSPHRASE).expect("create");
    let temp = temp_of(&path);
    std::fs::write(&temp, b"left by a crash").expect("write");
    set_mode(&temp, 0o644);

    store.generate_key("issuer").expect("the save goes through");
    assert!(!temp.exists(), "the temp file became the store");
    assert_eq!(mode(&path), 0o600);
    drop(store);
    let reopened = KeyStore::open(&path, PASSPHRASE).expect("open");
    assert!(reopened.has_key("issuer"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A symlink at the temp path would have a save truncate and overwrite the file it
/// points at. The link is removed, and the save writes a file of its own.
#[test]
fn a_save_never_writes_through_a_symlink_at_its_temp_path() {
    let dir = store_dir("owner-only-link");
    let path = dir.join("keys.json");
    let store = KeyStore::create(&path, PASSPHRASE).expect("create");
    let victim = dir.join("victim.txt");
    std::fs::write(&victim, b"untouched").expect("write");
    std::os::unix::fs::symlink(&victim, temp_of(&path)).expect("link");

    store.generate_key("issuer").expect("the save goes through");
    assert_eq!(std::fs::read(&victim).expect("the victim"), b"untouched");
    assert!(
        std::fs::symlink_metadata(&path)
            .expect("the store")
            .file_type()
            .is_file(),
        "the store is a file, not the link"
    );
    assert_eq!(mode(&path), 0o600);
    let _ = std::fs::remove_dir_all(&dir);
}
