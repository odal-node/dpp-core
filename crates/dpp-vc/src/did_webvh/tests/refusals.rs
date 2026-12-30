//! Logs that break one rule each, and are refused for it.
//!
//! Every entry here is hashed and signed as it should be unless its hash or signature is
//! what is wrong, so nothing but the rule under test can be the cause.

use serde_json::{Value, json};

use super::super::{DidWebvhError, DidWebvhHistory, LogEntryError};
use super::common::{Draft, Log, document, multihash, multikey, now, proof};

fn refused(log: &Log, number: usize, reason: LogEntryError, why: &str) {
    let expected = DidWebvhError::Entry { number, reason };
    assert_eq!(log.read(), Err(expected), "{why}");
}

/// A change to a finished entry, without hashing or signing it again.
type Edit = fn(&mut Value);

fn parameter(name: &str) -> LogEntryError {
    LogEntryError::Parameter(name.to_owned())
}

/// The control. A refusal below means something only if these are accepted.
#[test]
fn the_logs_these_are_made_from_are_valid() {
    let log = Log::start()
        .then(|_| {})
        .moved_to("volta.example")
        .then(|_| {});
    assert_eq!(log.read().expect("a history").versions().len(), 4);
}

#[test]
fn an_entry_that_was_edited_moved_or_left_out() {
    let three = || Log::start().then(|_| {}).then(|_| {});
    let mut log = three();
    log.entries[1]["state"]["note"] = json!("edited");
    refused(&log, 2, LogEntryError::VersionId, "edited");
    let mut log = three();
    log.entries.remove(1);
    refused(&log, 2, LogEntryError::VersionId, "left out");
    let mut log = three();
    log.entries.swap(1, 2);
    refused(&log, 2, LogEntryError::VersionId, "swapped");
    let mut log = three();
    log.entries.remove(0);
    refused(&log, 1, parameter("method"), "without its first entry");
    let log = Log::start().then(|draft| draft.number = 3);
    refused(&log, 2, LogEntryError::VersionId, "a number left out");
    let log = Log::start().then(|draft| draft.before = "1-Qm".to_owned());
    refused(&log, 2, LogEntryError::VersionId, "after another entry");
}

#[test]
fn a_first_entry_that_is_not_the_one_the_code_stands_for() {
    // A forger's own first entry, under the maker's DID.
    let maker = Log::start();
    let forged = Log::start_with(|draft| draft.time = "2024-03-02T12:00:00Z".to_owned());
    let answer = DidWebvhHistory::read(&maker.did, &forged.text(), now());
    let expected = DidWebvhError::Entry {
        number: 1,
        reason: LogEntryError::Scid,
    };
    assert_eq!(answer, Err(expected.clone()), "another code");

    // The same with the maker's code written into it.
    let code = |did: &str| did.split(':').nth(2).expect("a code").to_owned();
    let text = forged.text().replace(&code(&forged.did), &code(&maker.did));
    let answer = DidWebvhHistory::read(&maker.did, &text, now());
    assert_eq!(answer, Err(expected), "the maker's code");
}

#[test]
fn a_time_that_is_not_utc_not_later_or_in_the_future() {
    for time in [
        "2024-03-01T12:00:00Z",
        "2024-02-01T12:00:00Z",
        "2026-12-24T12:05:01Z",
        "2025-03-01T12:00:00+01:00",
        "2025-03-01T12:00:00-00:00",
        "2025-03-01 12:00:00Z",
        "2025-03-01T12:00:00",
        "yesterday",
    ] {
        let log = Log::start().then(|draft| draft.time = time.to_owned());
        refused(&log, 2, LogEntryError::VersionTime, time);
    }
    for time in ["2026-12-24T12:05:00Z", "2025-03-01T12:00:00.5+00:00"] {
        let log = Log::start().then(|draft| draft.time = time.to_owned());
        assert!(log.read().is_ok(), "{time}");
    }
}

#[test]
fn a_signature_by_somebody_else_or_of_another_kind() {
    let log = Log::start().then(|draft| draft.signer = "thief");
    refused(&log, 2, LogEntryError::UnauthorizedKey, "a stranger's key");

    // A new list of keys counts from the next entry on, not for the entry that brings it.
    let log = Log::start().then(|draft| {
        draft.parameters = json!({"updateKeys": [multikey("thief")]});
        draft.signer = "thief";
    });
    refused(
        &log,
        2,
        LogEntryError::UnauthorizedKey,
        "a key that lists itself",
    );
    let rotated = |signer| {
        let new = json!({"updateKeys": [multikey("new")]});
        let log = Log::start().then(|draft| draft.parameters = new);
        log.then(|draft| draft.signer = signer)
    };
    assert!(
        rotated("new").read().is_ok(),
        "the new key signs from then on"
    );
    refused(
        &rotated("update"),
        3,
        LogEntryError::UnauthorizedKey,
        "the old key",
    );

    let edits: [(&str, Edit); 9] = [
        ("no proof", |entry| entry["proof"] = json!([])),
        ("another signature", |entry| {
            let other = proof(&json!({"another": "text"}), "update", "eddsa-jcs-2022");
            entry["proof"] = json!([other]);
        }),
        ("another cryptosuite", |entry| {
            let unsigned = without_proof(entry);
            entry["proof"] = json!([proof(&unsigned, "update", "ecdsa-jcs-2019")]);
        }),
        ("another purpose", |entry| {
            entry["proof"][0]["proofPurpose"] = json!("authentication");
        }),
        ("another type", |entry| {
            entry["proof"][0]["type"] = json!("Other")
        }),
        ("an edited proof", |entry| {
            entry["proof"][0]["created"] = json!("2020-01-01T00:00:00Z");
        }),
        ("a key named twice, differently", |entry| {
            let (good, bad) = (multikey("update"), multikey("thief"));
            let name = format!("did:key:{good}#{bad}");
            entry["proof"][0]["verificationMethod"] = json!(name);
        }),
        ("no signature value", |entry| {
            entry["proof"][0]["proofValue"] = Value::Null;
        }),
        ("a second proof that is wrong", |entry| {
            let good = entry["proof"][0].clone();
            let other = proof(&json!({"another": "text"}), "update", "eddsa-jcs-2022");
            entry["proof"] = json!([good, other]);
        }),
    ];
    for (why, edit) in edits {
        let mut log = Log::start().then(|_| {});
        edit(&mut log.entries[1]);
        refused(&log, 2, LogEntryError::Proof, why);
    }
}

fn without_proof(entry: &Value) -> Value {
    let mut entry = entry.clone();
    entry.as_object_mut().expect("an object").remove("proof");
    entry
}

/// With the next key announced, a thief who has today's key can do nothing with it.
#[test]
fn a_key_that_was_not_announced() {
    let hash = |name: &str| multihash(multikey(name).as_bytes());
    let announcing =
        || Log::start_with(|draft| draft.parameters["nextKeyHashes"] = json!([hash("next")]));
    let bring = |name: &'static str| {
        move |draft: &mut Draft| {
            draft.parameters = json!({"updateKeys": [multikey(name)], "nextKeyHashes": []});
            draft.signer = name;
        }
    };
    assert!(
        announcing().then(bring("next")).read().is_ok(),
        "the control"
    );
    let log = announcing().then(bring("update"));
    refused(&log, 2, LogEntryError::UnannouncedKey, "today's key again");
    let log = announcing().then(bring("thief"));
    refused(&log, 2, LogEntryError::UnannouncedKey, "a stranger's key");
    let log = announcing().then(|draft| {
        bring("next")(draft);
        draft.parameters["updateKeys"] = json!([multikey("next"), multikey("thief")]);
    });
    refused(
        &log,
        2,
        LogEntryError::UnannouncedKey,
        "a stranger's beside it",
    );
    let log = announcing().then(|draft| {
        bring("next")(draft);
        draft.signer = "update";
    });
    refused(
        &log,
        2,
        LogEntryError::UnauthorizedKey,
        "signed by today's key",
    );
    refused(
        &announcing().then(|_| {}),
        2,
        parameter("updateKeys"),
        "unsaid",
    );
    let log = announcing().then(|draft| {
        bring("next")(draft);
        draft.parameters = json!({"updateKeys": [multikey("next")]});
    });
    refused(&log, 2, parameter("nextKeyHashes"), "the next one unsaid");
}

/// The control for the test below: what the method allows is read, `null` included.
#[test]
fn every_parameter_with_a_value_it_may_have() {
    for (name, value) in [
        ("nextKeyHashes", json!([])),
        ("watchers", json!(["https://watcher.example"])),
        ("watchers", json!([])),
        ("portable", json!(false)),
        ("deactivated", json!(false)),
        ("ttl", json!(0)),
        ("ttl", json!(2_147_483_648_u64)),
        ("witness", json!({})),
        ("nextKeyHashes", Value::Null),
        ("watchers", Value::Null),
        ("portable", Value::Null),
        ("deactivated", Value::Null),
        ("ttl", Value::Null),
        ("witness", Value::Null),
    ] {
        let log = Log::start_with(|draft| draft.parameters[name] = value.clone());
        assert!(log.read().is_ok(), "{name}: {value}");
    }
}

#[test]
fn a_parameter_that_is_unknown_wrong_or_in_the_wrong_place() {
    for (name, value) in [
        ("method", json!("did:webvh:0.5")),
        ("method", Value::Null),
        ("scid", Value::Null),
        ("updateKeys", json!("not a list")),
        ("updateKeys", json!([1])),
        ("nextKeyHashes", json!({})),
        ("watchers", json!([true])),
        ("portable", json!("yes")),
        ("deactivated", json!(1)),
        ("ttl", json!(-1)),
        ("ttl", json!(2_147_483_649_u64)),
        ("prerotation", json!(true)),
    ] {
        let log = Log::start_with(|draft| draft.parameters[name] = value.clone());
        refused(&log, 1, parameter(name), &format!("{name}: {value}"));
    }
    for name in ["method", "scid", "updateKeys"] {
        let log = Log::start_with(|draft| {
            let parameters = draft.parameters.as_object_mut().expect("an object");
            parameters.remove(name);
        });
        refused(&log, 1, parameter(name), name);
    }
    for (name, value) in [("scid", json!("Qm")), ("portable", json!(true))] {
        let log = Log::start().then(|draft| draft.parameters[name] = value);
        refused(&log, 2, parameter(name), name);
    }
    let one = json!({"threshold": 1, "witnesses": [{"id": "did:key:z6Mk"}]});
    let log = Log::start().then(|draft| draft.parameters["witness"] = one);
    refused(&log, 2, LogEntryError::Witnesses, "witnesses from now on");
}

#[test]
fn a_document_of_another_did_or_a_move_that_is_not_allowed() {
    let other = Log::start_with(|draft| draft.time = "2024-03-02T12:00:00Z".to_owned()).did;
    let log = Log::start().then(|draft| draft.document = document(&other, "first"));
    refused(&log, 2, LogEntryError::DocumentId, "another code");
    for id in [json!("did:web:acme.example"), Value::Null] {
        let log = Log::start().then(|draft| draft.document["id"] = id);
        refused(&log, 2, LogEntryError::DocumentId, "not a did:webvh");
    }

    let new = |log: &Log| log.did.replace("acme", "volta");
    let start = Log::start();
    let did = new(&start);
    let log = start.then(|draft| draft.document = document(&did, "first"));
    refused(&log, 2, LogEntryError::Move, "the old address is not named");
    let fixed = Log::start_with(|draft| draft.parameters["portable"] = json!(false));
    let log = fixed.moved_to("volta.example");
    refused(&log, 2, LogEntryError::Move, "it may not move");
    let given_up = Log::start().then(|draft| draft.parameters = json!({"portable": false}));
    let log = given_up.moved_to("volta.example");
    refused(&log, 3, LogEntryError::Move, "it may no longer move");
    // The specification does not say which entry decides here. `didwebvh-ts` 3.2.1 refuses it
    // too. A maker who wants both makes two entries.
    let (old, new) = ("acme.example", "volta.example");
    let both = Log::start().then(|draft| {
        let did = draft.document["id"].as_str().expect("a DID").to_owned();
        draft.document = super::common::document(&did.replace(old, new), "first");
        draft.document["alsoKnownAs"] = json!([did]);
        draft.parameters = json!({"portable": false});
    });
    refused(
        &both,
        2,
        LogEntryError::Move,
        "it moves and gives up moving at once",
    );
}

#[test]
fn an_entry_after_the_end() {
    let log = Log::start().then(|draft| draft.parameters = json!({"deactivated": true}));
    let log = log.then(|draft| draft.parameters = json!({"deactivated": false}));
    refused(&log, 3, LogEntryError::AfterDeactivation, "brought back");
}

#[test]
fn a_text_that_is_not_a_log() {
    let log = Log::start();
    let read = |text: &str| DidWebvhHistory::read(&log.did, text, now());
    for text in ["", "\n"] {
        assert_eq!(read(text), Err(DidWebvhError::EmptyLog), "{text:?}");
    }
    let line = log.text();
    let unknown = line.replacen('{', r#"{"note":"","#, 1);
    let missing = line.replacen(r#""versionTime""#, r#""time""#, 1);
    let single = line.replacen(r#""proof":["#, r#""proof":[["#, 1);
    for text in [
        "{}",
        "[]",
        "null",
        "\u{feff}{}",
        &unknown,
        &missing,
        &single,
    ] {
        let expected = DidWebvhError::Entry {
            number: 1,
            reason: LogEntryError::NotAnEntry,
        };
        assert_eq!(read(text), Err(expected), "{text}");
    }
    let blank = format!("{line}\n{line}");
    assert!(matches!(
        read(&blank),
        Err(DidWebvhError::Entry { number: 2, .. })
    ));
    let not_ours = DidWebvhHistory::read("did:web:acme.example", &line, now());
    assert_eq!(not_ours, Err(DidWebvhError::NotDidWebvh));
}
