//! What reading a log costs: about its size, and not its size times the proofs or the keys in it.
//! For the file of the witnesses, `witnesses.rs` has the same.

use serde_json::{Map, Value, json};

use super::super::parameters::Parameters;
use super::super::proof::ENTRIES_HASHED;
use super::common::Log;

/// An entry may carry any number of proofs, the same one again and again included.
#[test]
fn an_entry_is_hashed_once_for_all_its_proofs() {
    let mut log = Log::start().then(|_| {});
    for entry in &mut log.entries {
        let proof = entry["proof"][0].clone();
        entry["proof"] = Value::Array(vec![proof; 50]);
    }
    let before = ENTRIES_HASHED.get();
    log.read().expect("a history");
    assert_eq!(ENTRIES_HASHED.get() - before, 2, "one hash for each entry");
}

fn given(value: Value) -> Map<String, Value> {
    serde_json::from_value(value).expect("an object")
}

/// A log may name many keys once and then have many entries that say nothing about them.
#[test]
fn keys_that_stay_as_they_were_are_not_copied() {
    let first = given(json!({
        "method": "did:webvh:1.0",
        "scid": "Qm",
        "updateKeys": ["a", "b"],
    }));
    let first = Parameters::after(None, &first).expect("settings");
    let second = Parameters::after(Some(&first), &Map::new()).expect("settings");
    assert!(second.update_keys.is_shared_with(&first.update_keys));
    let changed = given(json!({"updateKeys": ["a", "b"]}));
    let third = Parameters::after(Some(&second), &changed).expect("settings");
    assert!(!third.update_keys.is_shared_with(&second.update_keys));
    let keys = third.update_keys.as_set();
    assert!(keys.contains("a") && !keys.contains("c"));
}

/// One key named twice is not one key, as the reader of a log has always counted it.
#[test]
fn a_single_key_is_one_the_entry_names_once() {
    let single = |keys: Value| {
        let first = given(json!({"method": "did:webvh:1.0", "scid": "Qm", "updateKeys": keys}));
        let settings = Parameters::after(None, &first).expect("settings");
        settings.update_keys.single().cloned()
    };
    assert_eq!(single(json!(["a"])).as_deref(), Some("a"));
    assert_eq!(single(json!(["a", "a"])), None);
    assert_eq!(single(json!(["a", "b"])), None);
    assert_eq!(single(json!([])), None);
}
