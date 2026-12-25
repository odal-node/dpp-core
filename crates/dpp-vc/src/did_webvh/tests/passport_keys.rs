//! Which keys for passports the next entry lists, whoever listed them before.

use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::{KeyBackend, KeyEntry, MemoryKeyStore};
use serde_json::{Value, json};

use super::super::{DidWebvhChangeKeys, DidWebvhLog, DidWebvhWriteError};
use super::common::{Log, document, key, multihash, multikey, now};
use super::maker::{
    FixedKeys, MAKER, days, passport, passport_by, public, started, store, verifies,
};
use crate::did_builder::document_of;

#[test]
fn a_stolen_passport_key_is_withdrawn() {
    let store = store();
    let mut log = started(&store);
    let stolen = passport(&log, &store);
    store.revoke_and_rotate(MAKER).expect("a new key");
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    log.update_keys(&store, MAKER, &keys, days(100))
        .expect("a change");
    assert!(!verifies(&log, &stolen));
    assert!(verifies(&log, &passport(&log, &store)));
}

/// The computer with the passport keys is gone. The change key was in a drawer, so the maker
/// goes on with a new computer, and the passports from the old one keep verifying.
#[test]
fn a_broken_computer_takes_no_passport_with_it() {
    let broken = store();
    let mut log = started(&broken);
    let old = passport(&log, &broken);
    let old_key = broken.load_key(MAKER).expect("the key").public_key();
    drop(broken);

    let store = store();
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    log.update_keys(&store, MAKER, &keys, days(100))
        .expect("a change");
    let new = passport(&log, &store);
    assert!(verifies(&log, &old) && verifies(&log, &new));

    let keys = DidWebvhChangeKeys {
        signer: &key("third"),
        next: &[public("fourth")],
    };
    log.move_to("volta.example", &store, MAKER, &keys, days(200))
        .expect("a move");
    assert!(verifies(&log, &old) && verifies(&log, &new));

    // It was not broken after all: somebody has it.
    let keys = DidWebvhChangeKeys {
        signer: &key("fourth"),
        next: &[public("fifth")],
    };
    log.withdraw(&[old_key], &store, MAKER, &keys, days(300))
        .expect("a change");
    assert!(!verifies(&log, &old) && verifies(&log, &new));
    log.finish(&store, MAKER, &key("fifth"), days(400))
        .expect("an end");
    assert!(!verifies(&log, &old) && verifies(&log, &new));
}

#[test]
fn a_key_is_withdrawn_in_the_place_that_has_it() {
    let store = store();
    let mut log = started(&store);
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    let current = store.load_key(MAKER).expect("the key").public_key();
    for (why, stolen) in [
        ("the store would list it again", current.clone()),
        ("nobody listed it", public("somebody")),
    ] {
        let answer = log.withdraw(&[stolen], &store, MAKER, &keys, days(100));
        assert_eq!(answer, Err(DidWebvhWriteError::CannotWithdraw), "{why}");
    }
    store.revoke_and_rotate(MAKER).expect("a new key");
    let answer = log.withdraw(&[current], &store, MAKER, &keys, days(100));
    assert_eq!(answer, Ok(()), "the store has revoked it");
}

/// The end is for good, so it does not list a key that the store has revoked, also when the
/// maker forgot to publish that.
#[test]
fn a_key_revoked_before_the_end_is_not_listed_for_ever() {
    let store = store();
    let mut log = started(&store);
    let stolen = passport(&log, &store);
    store.revoke_and_rotate(MAKER).expect("a new key");
    let genuine = passport(&log, &store);
    log.finish(&store, MAKER, &key("second"), days(100))
        .expect("an end");
    assert!(log.history().is_finished());
    assert!(!verifies(&log, &stolen) && verifies(&log, &genuine));
}

/// A key that was once on the machine that signs may be in somebody's hands. Being withdrawn
/// does not make it a change key.
#[test]
fn a_former_passport_key_is_no_change_key() {
    let store = store();
    let mut log = started(&store);
    let listed = store.load_key(MAKER).expect("the key").public_key();
    store.revoke_and_rotate(MAKER).expect("a new key");
    let never_listed = store.load_key(MAKER).expect("the key").public_key();
    store.revoke_and_rotate(MAKER).expect("a new key");
    let mut change = |signer: &KeyEntry, store: &MemoryKeyStore, next: &PublicKey, day| {
        let next = [next.clone(), public(&format!("after-{day}"))];
        let keys = DidWebvhChangeKeys {
            signer,
            next: &next,
        };
        log.update_keys(store, MAKER, &keys, days(day))
    };
    let second = key("second");
    let in_use = Err(DidWebvhWriteError::KeyInUse);
    assert_eq!(change(&second, &store, &listed, 100), in_use);
    assert_eq!(change(&second, &store, &never_listed, 100), in_use);
    assert_eq!(change(&second, &store, &public("spare"), 100), Ok(()));

    // Another store knows nothing of it. The log does.
    let other = self::store();
    let next = key("after-100");
    assert_eq!(change(&next, &other, &listed, 200), in_use);
    assert_eq!(change(&next, &other, &public("fourth"), 200), Ok(()));
}

/// A computer restored from an old copy still has the key that was withdrawn.
#[test]
fn a_withdrawn_key_does_not_come_back_with_an_old_copy() {
    let mut log = DidWebvhLog::start(
        "acme.example",
        &FixedKeys(vec!["stolen"]),
        MAKER,
        &DidWebvhChangeKeys {
            signer: &key("first"),
            next: &[public("second")],
        },
        days(0),
    )
    .expect("a log");
    let new = FixedKeys(vec!["new"]);
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    let stolen = [public("stolen")];
    log.withdraw(&stolen, &new, MAKER, &keys, days(100))
        .expect("a change");

    let restored = FixedKeys(vec!["stolen"]);
    let keys = DidWebvhChangeKeys {
        signer: &key("third"),
        next: &[public("fourth")],
    };
    let withdrawn = Err(DidWebvhWriteError::KeyWithdrawn);
    assert_eq!(
        log.update_keys(&restored, MAKER, &keys, days(200)),
        withdrawn
    );
    assert_eq!(
        log.finish(&restored, MAKER, &key("third"), days(200)),
        withdrawn
    );

    // As an older key of the backend, it is only left out.
    let rotated = FixedKeys(vec!["newer", "stolen"]);
    log.update_keys(&rotated, MAKER, &keys, days(200))
        .expect("a change");
    for (name, is_good) in [("stolen", false), ("new", true), ("newer", true)] {
        assert_eq!(verifies(&log, &passport_by(&log, name)), is_good, "{name}");
    }
}

/// The other way round: a key that signs changes, or waits for one, is no passport key.
#[test]
fn a_change_key_is_no_passport_key() {
    let mut log = started(&FixedKeys(vec!["old"]));
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    let in_use = Err(DidWebvhWriteError::KeyInUse);
    for backend in [
        vec!["first"],
        vec!["new", "first"],
        vec!["spare"],
        vec!["second"],
        vec!["third"],
    ] {
        let store = FixedKeys(backend.clone());
        let answer = log.update_keys(&store, MAKER, &keys, days(100));
        assert_eq!(answer, in_use, "{backend:?}");
        if backend != ["third"] {
            let answer = log.finish(&store, MAKER, &key("second"), days(100));
            assert_eq!(answer, in_use, "{backend:?}");
        }
    }
    let store = FixedKeys(vec!["new", "old"]);
    assert_eq!(log.update_keys(&store, MAKER, &keys, days(100)), Ok(()));
}

/// It can say more than this library would carry on, or use one key for two things.
#[test]
fn a_log_of_another_program_is_read_and_not_changed() {
    let did = "did:webvh:{SCID}:acme.example";
    let ours = |name: &str| document_of(did, Some(&public(name)), &[]);
    let with = |change: fn(&mut Value)| {
        let mut document = ours("first");
        change(&mut document);
        document
    };
    let is_ours = |document: Value, announced: Value| {
        let log = Log::start_with(|draft| {
            draft.document = document;
            draft.parameters["nextKeyHashes"] = announced;
        });
        assert!(log.read().is_ok());
        match DidWebvhLog::open(&log.did, &log.text(), now()) {
            Ok(_) => true,
            Err(error) => {
                assert_eq!(error, DidWebvhWriteError::AnotherProgram);
                false
            }
        }
    };
    let hash = |name: &str| json!([multihash(multikey(name).as_bytes())]);
    assert!(is_ours(ours("first"), hash("next")), "the control");
    assert!(
        is_ours(document_of(did, None, &[]), hash("next")),
        "no key at all"
    );
    for (what, document) in [
        ("another kind of method", document(did, "first")),
        ("one more member", with(|d| d["service"] = json!([]))),
        (
            "one more context",
            with(|d| d["@context"] = json!(["https://a.example"])),
        ),
        (
            "a word about a key",
            with(|d| d["verificationMethod"][0]["comment"] = json!("old")),
        ),
        (
            "a key that may not sign",
            with(|d| d["assertionMethod"] = json!([])),
        ),
        (
            "a use without a key",
            with(|d| d["verificationMethod"] = json!([])),
        ),
        (
            "no key and a use",
            with(|d| *d = json!({"id": d["id"], "authentication": []})),
        ),
    ] {
        assert!(!is_ours(document, hash("next")), "{what}");
    }
    assert!(
        !is_ours(ours("update"), hash("next")),
        "a passport key signs changes"
    );
    assert!(
        !is_ours(ours("first"), hash("first")),
        "a passport key is announced"
    );
}
