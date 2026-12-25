//! A store is made by `create` and read by the two doors, which never make one.

use std::path::{Path, PathBuf};

use super::super::store::{remove_temp, write_new};
use super::common::temp_path;
use crate::keystore::{KeyBackend, KeyStore, KeyStoreMissing};

const PASSPHRASE: &str = "test-passphrase";

/// The path a refusal names: the store file with its directory resolved, as the lock
/// settles it.
fn resolved(path: &Path) -> PathBuf {
    let dir = path.parent().expect("a directory");
    dir.canonicalize()
        .expect("the directory exists")
        .join(path.file_name().expect("a file name"))
}

fn missing(opened: anyhow::Result<KeyStore>) -> KeyStoreMissing {
    match opened {
        Ok(_) => panic!("a path with no file opened"),
        Err(error) => error
            .downcast_ref::<KeyStoreMissing>()
            .cloned()
            .unwrap_or_else(|| panic!("refused, but not as KeyStoreMissing: {error:#}")),
    }
}

/// Neither door makes a store where none is, so a mistyped path, or a volume that is
/// not mounted, cannot come up as an empty store that the next key fills.
#[test]
fn an_open_of_a_path_with_no_file_is_refused_and_writes_no_store() {
    let path = temp_path("create-missing");
    let expected = KeyStoreMissing {
        path: resolved(&path),
    };

    assert_eq!(missing(KeyStore::open(&path, PASSPHRASE)), expected);
    assert_eq!(
        missing(KeyStore::open_and_migrate(&path, PASSPHRASE)),
        expected
    );
    assert!(!path.exists(), "neither door wrote a store");
    assert!(
        expected
            .to_string()
            .contains(&expected.path.display().to_string()),
        "the message names the path: {expected}"
    );

    // The refusal let go of the lock, so the store can be made at once.
    KeyStore::create(&path, PASSPHRASE).expect("create after the refusals");
}

/// `create` writes the store before it returns, so a restart that comes before any key
/// opens it, and finds it empty.
#[test]
fn a_created_store_is_written_at_once_and_opens_empty() {
    let path = temp_path("create-written");
    let store = KeyStore::create(&path, PASSPHRASE).expect("create");
    assert!(path.exists(), "written before `create` returned");
    drop(store);

    let reopened = KeyStore::open(&path, PASSPHRASE).expect("the made store opens");
    assert!(
        reopened.list().expect("list").is_empty(),
        "and holds no key"
    );
}

/// `create` never replaces what is at the path: not a store and its keys, and not a
/// file that is no store.
#[test]
fn create_refuses_a_path_where_a_file_is() {
    let path = temp_path("create-existing");
    let store = KeyStore::create(&path, PASSPHRASE).expect("create");
    let issuer = store.generate_key("issuer").expect("generate");
    drop(store);
    let on_disk = std::fs::read(&path).expect("the store");

    let Err(refused) = KeyStore::create(&path, PASSPHRASE) else {
        panic!("a second create replaced a store");
    };
    assert!(
        refused.to_string().contains("already exists"),
        "{refused:#}"
    );
    assert_eq!(
        std::fs::read(&path).expect("the store"),
        on_disk,
        "left as it was"
    );
    let reopened = KeyStore::open(&path, PASSPHRASE).expect("open");
    assert_eq!(
        reopened.load_key("issuer").expect("load").fingerprint,
        issuer.fingerprint,
        "the key is still there"
    );
    drop(reopened);

    let other = temp_path("create-other-file");
    std::fs::write(&other, b"not a store").expect("write");
    assert!(
        KeyStore::create(&other, PASSPHRASE).is_err(),
        "a file that is no store"
    );
    assert_eq!(std::fs::read(&other).expect("the file"), b"not a store");
}

/// The commit claims the path again. A file written there after `create` looked, by a
/// process that takes no lock, as a restore can, is left as it is, and no temp file stays.
#[test]
fn the_creating_commit_never_replaces_a_file_that_appeared() {
    let dir = crate::test_support::temp_dir("create-commit");
    std::fs::create_dir_all(&dir).expect("make the directory");
    let path = dir.join("keys.json");
    std::fs::write(&path, b"restored").expect("write");

    let Err(refused) = write_new(&path, b"empty store") else {
        panic!("the commit replaced a file that appeared");
    };
    assert!(
        refused.to_string().contains("already exists"),
        "{refused:#}"
    );
    assert_eq!(std::fs::read(&path).expect("the file"), b"restored");
    assert_eq!(
        std::fs::read_dir(&dir).expect("the directory").count(),
        1,
        "no temp file is left beside it"
    );

    let free = dir.join("free.json");
    write_new(&free, b"empty store").expect("a free path is written");
    assert_eq!(std::fs::read(&free).expect("the file"), b"empty store");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A symlink whose target is missing, as one into a volume that is not mounted is, is
/// refused by `create`, which would replace the link, and by `open`, which finds no
/// store.
#[cfg(unix)]
#[test]
fn a_symlink_to_a_missing_target_is_neither_created_nor_opened() {
    let dir = crate::test_support::temp_dir("create-dangling");
    std::fs::create_dir_all(&dir).expect("make the directory");
    let link = dir.join("keys.json");
    std::os::unix::fs::symlink(dir.join("unmounted").join("keys.json"), &link).expect("link");

    let Err(refused) = KeyStore::create(&link, PASSPHRASE) else {
        panic!("create replaced a symlink");
    };
    assert!(
        refused.to_string().contains("already exists"),
        "{refused:#}"
    );
    assert!(
        std::fs::symlink_metadata(&link)
            .expect("the link")
            .file_type()
            .is_symlink(),
        "the link is still a link"
    );
    assert_eq!(
        missing(KeyStore::open(&link, PASSPHRASE)).path,
        resolved(&link)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A temporary file is a whole copy of the store, so one that stays is named in the log.
/// One that is gone already is what was wanted.
#[test]
#[tracing_test::traced_test]
fn a_temporary_copy_that_cannot_be_removed_is_named_in_the_log() {
    let dir = crate::test_support::temp_dir("remove-temp");
    std::fs::create_dir_all(&dir).expect("make the directory");
    remove_temp(&dir.join("gone"));
    assert!(!logs_contain("could not remove"));

    // A directory is not removed as a file is.
    let stays = dir.join(".keys.json.tmp.1");
    std::fs::create_dir(&stays).expect("a directory in its place");
    remove_temp(&stays);
    assert!(logs_contain(
        "could not remove a temporary copy of the key store"
    ));
    assert!(logs_contain(".keys.json.tmp.1"));
    let _ = std::fs::remove_dir_all(&dir);
}
