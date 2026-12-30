//! A store file of a later format than this build writes.

use std::path::Path;

use serde_json::{Value, json};

use super::common::*;
use crate::keystore::{KeyStore, KeyStoreTooNew};
use crate::test_support::{PASSPHRASE, new_passphrase};

/// A store with one key, closed, as the JSON of its file.
fn closed_store(label: &str) -> (Value, std::path::PathBuf) {
    let (store, path) = temp_store_at(label);
    store.generate_key("issuer").expect("a key");
    drop(store);
    let file = serde_json::from_slice(&std::fs::read(&path).expect("the file")).expect("JSON");
    (file, path)
}

/// How each door answers: the strict one, and the one that upgrades.
fn both_doors(path: &Path, passphrase: &str) -> [anyhow::Error; 2] {
    let refused = |opened: anyhow::Result<KeyStore>| match opened {
        Ok(_) => panic!("{} was opened", path.display()),
        Err(error) => error,
    };
    [
        refused(KeyStore::open(path, passphrase)),
        refused(KeyStore::open_and_migrate(path, passphrase)),
    ]
}

/// An older build would drop what it does not know at its next save, or call the file
/// tampered with. Neither may depend on how the later format differs.
#[test]
fn a_file_of_a_later_format_is_refused_by_both_doors_and_left_as_it_is() {
    let (current, path) = closed_store("later-format");
    let changed = |change: fn(&mut Value)| {
        let mut file = current.clone();
        change(&mut file);
        file
    };
    let cases = [
        (5, changed(|file| file["version"] = 5.into())),
        (
            5,
            changed(|file| {
                file["version"] = 5.into();
                file["policy"] = "a member this build does not know".into();
            }),
        ),
        (
            6,
            changed(|file| {
                file["version"] = 6.into();
                file["keys"] = json!(["a shape this build cannot read"]);
            }),
        ),
        (u64::MAX, changed(|file| file["version"] = u64::MAX.into())),
    ]
    .map(|(found, file)| (found, file.to_string()));
    // Values that are JSON and that a parser may still refuse: a number no `f64` holds, and
    // lists inside lists.
    let deep = format!("{}{}", "[".repeat(200), "]".repeat(200));
    let unreadable = ["1e400", &deep].map(|value| {
        let member = format!("\"version\":5,\"policy\":{value}");
        let file = current.to_string().replace("\"version\":4", &member);
        assert!(file.contains(&member));
        (5, file)
    });
    for (found, file) in cases.into_iter().chain(unreadable) {
        let bytes = file.into_bytes();
        std::fs::write(&path, &bytes).expect("write the file");
        // The passphrase does not matter: the format is asked first.
        for passphrase in [PASSPHRASE.clone(), new_passphrase()] {
            for error in both_doors(&path, &passphrase) {
                let refusal = error
                    .downcast_ref::<KeyStoreTooNew>()
                    .unwrap_or_else(|| panic!("refused as something else: {error:#}"));
                assert_eq!((refusal.found, refusal.supported), (found, 4));
                assert!(!error.to_string().contains("tamper"), "{error:#}");
            }
        }
        assert_eq!(std::fs::read(&path).expect("the file"), bytes);
    }
    let _ = std::fs::remove_file(&path);
}

/// The oldest files are a bare map of keys, and a key may be called `version`.
#[test]
fn a_key_called_version_is_not_a_version() {
    let (current, path) = closed_store("key-called-version");
    let bare = json!({ "version": current["keys"]["issuer"] });
    std::fs::write(&path, bare.to_string()).expect("write the file");
    let error = KeyStore::open(&path, &PASSPHRASE)
        .map(drop)
        .expect_err("a file of the oldest format");
    assert!(
        error.downcast_ref::<KeyStoreTooNew>().is_none(),
        "{error:#}"
    );
    assert!(error.to_string().contains("Argon2id"), "{error:#}");
    let _ = std::fs::remove_file(&path);
}
