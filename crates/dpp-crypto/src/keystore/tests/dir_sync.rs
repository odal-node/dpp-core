//! A save syncs the store's directory, so the name its rename or link wrote survives a
//! crash. A crash cannot be staged here; what can be shown is that the sync opens the
//! directory a path names, and so is not skipped. Unix only, as the sync is.

#![cfg(unix)]

use std::path::Path;

use super::super::store::sync_dir_of;

#[test]
fn the_directory_a_path_names_is_opened_and_synced() {
    let dir = crate::test_support::temp_dir("dir-sync");
    std::fs::create_dir_all(&dir).expect("make the directory");
    sync_dir_of(&dir.join("keys.json")).expect("an existing directory syncs");

    let missing = dir.join("unmounted").join("keys.json");
    let error = sync_dir_of(&missing).expect_err("a missing directory is not let pass");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A bare file name has an empty parent, which names the current directory.
#[test]
fn a_bare_file_name_syncs_the_current_directory() {
    sync_dir_of(Path::new("keys.json")).expect("the current directory syncs");
}
