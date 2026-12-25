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

/// The key a store signs with is revoked there. An older one, which turns out to be stolen
/// after it was replaced, the store cannot revoke any more. The log can withdraw it.
#[test]
fn an_older_key_is_withdrawn_in_the_log() {
    let store = store();
    let mut log = started(&store);
    let older = store.load_key(MAKER).expect("the key").public_key();
    let stolen = passport(&log, &store);
    store.rotate_key(MAKER).expect("a new key");
    let current = store.load_key(MAKER).expect("the key").public_key();
    let mut turn = 0;
    let mut change = |withdrawn: &[PublicKey]| {
        let names = ["second", "third", "fourth", "fifth"];
        let keys = DidWebvhChangeKeys {
            signer: &key(names[turn]),
            next: &[public(names[turn + 1])],
        };
        let day = days(100 * (turn as i64 + 1));
        let answer = log.withdraw(withdrawn, &store, MAKER, &keys, day);
        turn += usize::from(answer.is_ok());
        answer.map(|()| log.clone())
    };
    let genuine = |log: &DidWebvhLog| passport(log, &store);
    let cannot = Err(DidWebvhWriteError::CannotWithdraw);
    assert_eq!(change(&[public("somebody")]), cannot, "nobody listed it");
    let log = change(&[]).expect("both are listed");
    assert!(verifies(&log, &stolen) && verifies(&log, &genuine(&log)));
    assert_eq!(change(&[current]), cannot, "the store signs with it");
    let log = change(&[older]).expect("a change");
    assert!(!verifies(&log, &stolen) && verifies(&log, &genuine(&log)));

    // The store still has it as a good key, and it does not come back.
    let mut log = change(&[]).expect("a change");
    assert!(!verifies(&log, &stolen) && verifies(&log, &genuine(&log)));
    log.finish(&store, MAKER, &key("fifth"), days(500))
        .expect("an end");
    assert!(!verifies(&log, &stolen) && verifies(&log, &genuine(&log)));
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

/// A key for changes makes one change here. Other programs may use one again, and whoever
/// found it after its first use could then make the next change.
#[test]
fn a_log_whose_change_keys_are_used_again_is_not_changed() {
    let hash = |name: &str| multihash(multikey(name).as_bytes());
    let start = |next: &[&str]| {
        Log::start_with(|draft| {
            let did = "did:webvh:{SCID}:acme.example";
            draft.document = document_of(did, Some(&public("first")), &[]);
            let next: Vec<_> = next.iter().map(|name| hash(name)).collect();
            draft.parameters["nextKeyHashes"] = json!(next);
        })
    };
    let then = |log: Log, signer: &'static str, keys: &[&str], next: &[&str]| {
        let keys: Vec<_> = keys.iter().map(|name| multikey(name)).collect();
        let next: Vec<_> = next.iter().map(|name| hash(name)).collect();
        log.then(|draft| {
            draft.signer = signer;
            draft.parameters = json!({"updateKeys": keys, "nextKeyHashes": next});
        })
    };
    let two = || then(start(&["b"]), "b", &["b"], &["c"]);
    for (what, log, is_ours) in [
        ("the control", two(), true),
        (
            "an end",
            then(then(two(), "c", &["c"], &[]), "c", &[], &[]),
            true,
        ),
        ("half an end", then(two(), "c", &["c"], &[]), false),
        ("none announced", start(&[]), false),
        (
            "no key, one announced",
            then(start(&[]), "update", &[], &["c"]),
            false,
        ),
        (
            "one not announced",
            then(start(&[]), "update", &["b"], &["c"]),
            false,
        ),
        (
            "one that is spent",
            then(start(&["b"]), "b", &["b"], &["update"]),
            false,
        ),
        (
            "the signer again",
            then(start(&["b"]), "b", &["b"], &["b", "c"]),
            false,
        ),
        (
            "two at once",
            then(start(&["b", "c"]), "b", &["b", "c"], &["d"]),
            false,
        ),
    ] {
        assert!(log.read().is_ok(), "{what}");
        let opened = DidWebvhLog::open(&log.did, &log.text(), now());
        let expected = (!is_ours).then_some(DidWebvhWriteError::AnotherProgram);
        assert_eq!(opened.err(), expected, "{what}");
    }
}

/// A key that is withdrawn here stays withdrawn. Another program can list it again, and the
/// next entry would carry it on as a good one.
#[test]
fn a_log_in_which_a_withdrawn_key_returns_is_not_changed() {
    let listing = |did: &str, names: &[&str]| {
        let keys: Vec<_> = names.iter().map(|name| public(name)).collect();
        document_of(did, keys.first(), &keys[1..])
    };
    let hash = |name: &str| json!([multihash(multikey(name).as_bytes())]);
    for (entries, is_ours) in [
        ([["p", "o"], ["q", "p"], ["q", "p"]], true),
        ([["p", "o"], ["q", "p"], ["r", "q"]], true),
        ([["p", "o"], ["q", "o"], ["q", "p"]], false),
        ([["p", "o"], ["q", "o"], ["p", "q"]], false),
    ] {
        let mut log = Log::start_with(|draft| {
            draft.document = listing("did:webvh:{SCID}:acme.example", &entries[0]);
            draft.parameters["nextKeyHashes"] = hash("b");
        });
        for (names, signer, next) in [(entries[1], "b", "c"), (entries[2], "c", "d")] {
            let did = log.did.clone();
            log = log.then(|draft| {
                draft.document = listing(&did, &names);
                draft.signer = signer;
                draft.parameters =
                    json!({"updateKeys": [multikey(signer)], "nextKeyHashes": hash(next)});
            });
        }
        assert!(log.read().is_ok(), "{entries:?}");
        let opened = DidWebvhLog::open(&log.did, &log.text(), now());
        let expected = (!is_ours).then_some(DidWebvhWriteError::AnotherProgram);
        assert_eq!(opened.err(), expected, "{entries:?}");
    }
}
