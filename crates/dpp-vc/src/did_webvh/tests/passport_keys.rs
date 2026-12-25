//! Which keys for passports the next entry lists, whoever listed them before.

use dpp_crypto::jws::{PublicKey, signer::sign_typed_with};
use dpp_crypto::keystore::{KeyBackend, KeyEntry, MemoryKeyStore};
use serde_json::{Value, json};

use super::super::{DidWebvhChangeKeys, DidWebvhLog, DidWebvhWriteError};
use super::common::{Log, document, key, multikey, now};
use super::maker::{MAKER, days, passport, public, started, store, verifies};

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

/// Another program can have written the log. What it says about a key is carried on, and what
/// has no place in the next document is not dropped without a word.
#[test]
fn a_log_of_another_program_is_carried_on() {
    let foreign = Log::start_with(|draft| {
        draft.document["@context"] = json!(["https://www.w3.org/ns/did/v1", "https://a.example"]);
        draft.document["verificationMethod"][0]["comment"] = json!("the old press");
    });
    let mut log = DidWebvhLog::open(&foreign.did, &foreign.text(), now()).expect("a log");
    let keys = DidWebvhChangeKeys {
        signer: &key("update"),
        next: &[public("next")],
    };
    let store = store();
    log.move_to("volta.example", &store, MAKER, &keys, now())
        .expect("a move");
    let kid = format!("{}#first", foreign.did);
    let old = sign_typed_with(&key("first"), &json!({}), &kid, None, None).expect("a token");
    assert!(verifies(&log, &old) && verifies(&log, &passport(&log, &store)));
    let document = &log.history().current().expect("a version").document;
    let kept = &document["verificationMethod"][1];
    assert_eq!(kept["id"], json!(format!("{}#first", log.did())));
    assert_eq!(kept["comment"], json!("the old press"));
    let contexts = document["@context"].as_array().expect("a list");
    assert!(contexts.contains(&json!("https://a.example")));
    assert_eq!(document["authentication"].as_array().map(Vec::len), Some(1));
    // A log that announced no key takes up doing so.
    let last = log.text().lines().last().expect("an entry");
    let last: Value = serde_json::from_str(last).expect("JSON");
    let announced = last["parameters"]["nextKeyHashes"].as_array();
    assert_eq!(announced.map(Vec::len), Some(1));
}

/// The log and the store both have a key under its thumbprint. What the log says about it
/// stays, unless it is another key that only stands under that name.
#[test]
fn a_key_that_both_know_is_listed_once_and_as_it_was() {
    let store = store();
    let own = store.load_key(MAKER).expect("the key").public_key();
    for (why, listed, comment) in [
        ("the same key", own.clone(), json!("the old press")),
        ("another key", public("other"), json!(null)),
    ] {
        let id = format!("#{}", own.thumbprint_uri());
        let foreign = Log::start_with(|draft| {
            let did = draft.document["id"].as_str().expect("a DID").to_owned();
            let id = format!("{did}{id}");
            draft.document["assertionMethod"] = json!([id]);
            draft.document["verificationMethod"] = json!([{
                "id": id,
                "type": "JsonWebKey",
                "controller": did,
                "publicKeyJwk": listed.published_jwk(),
                "comment": "the old press",
            }]);
        });
        let mut log = DidWebvhLog::open(&foreign.did, &foreign.text(), now()).expect("a log");
        let keys = DidWebvhChangeKeys {
            signer: &key("update"),
            next: &[public("next")],
        };
        log.update_keys(&store, MAKER, &keys, now())
            .expect("a change");
        assert!(verifies(&log, &passport(&log, &store)), "{why}");
        let document = &log.history().current().expect("a version").document;
        let methods = document["verificationMethod"].as_array().expect("a list");
        assert_eq!(methods.len(), 1, "{why}");
        assert_eq!(methods[0]["comment"], comment, "{why}");
        assert_eq!(
            document["assertionMethod"].as_array().map(Vec::len),
            Some(1),
            "{why}"
        );
    }
}

/// A method that may not sign passports does not start to.
#[test]
fn a_key_for_another_use_stays_one() {
    let foreign = Log::start_with(|draft| {
        let mut other = draft.document["verificationMethod"][0].clone();
        other["id"] = json!("#other");
        other["publicKeyMultibase"] = json!(multikey("other"));
        let methods = draft.document["verificationMethod"].as_array_mut();
        methods.expect("a list").push(other);
        draft.document["assertionMethod"] = json!(["#first"]);
        draft.document["authentication"] = json!(["#other"]);
    });
    let mut log = DidWebvhLog::open(&foreign.did, &foreign.text(), now()).expect("a log");
    let keys = DidWebvhChangeKeys {
        signer: &key("update"),
        next: &[public("next")],
    };
    log.update_keys(&store(), MAKER, &keys, now())
        .expect("a change");
    let token = |name: &str| {
        let kid = format!("{}#{name}", log.did());
        sign_typed_with(&key(name), &json!({}), &kid, None, None).expect("a token")
    };
    assert!(verifies(&log, &token("first")));
    assert!(!verifies(&log, &token("other")));
}

#[test]
fn a_member_that_would_be_lost_is_an_error() {
    let service = json!([{"id": "#shop", "type": "Shop"}]);
    let embedded = json!([{"id": "#embedded", "type": "Multikey"}]);
    for (name, value) in [
        ("service", &service),
        ("assertionMethod", &embedded),
        ("authentication", &embedded),
    ] {
        let foreign = Log::start_with(|draft| draft.document[name] = value.clone());
        let mut log = DidWebvhLog::open(&foreign.did, &foreign.text(), now()).expect("a log");
        let keys = DidWebvhChangeKeys {
            signer: &key("update"),
            next: &[public("next")],
        };
        let lost = Err(DidWebvhWriteError::UnknownMember(name.to_owned()));
        assert_eq!(log.update_keys(&store(), MAKER, &keys, now()), lost);
        assert_eq!(log.finish(&store(), MAKER, &key("update"), now()), lost);
    }
}

/// Other programs may use one key for passports and for changes. It can be withdrawn from
/// the passports, and does not end the log before that.
#[test]
fn a_key_for_both_uses_is_separated_first() {
    let did = "did:webvh:{SCID}:acme.example";
    let foreign = Log::start_with(|draft| draft.document = document(did, "update"));
    let mut log = DidWebvhLog::open(&foreign.did, &foreign.text(), now()).expect("a log");
    let store = store();
    let keys = DidWebvhChangeKeys {
        signer: &key("update"),
        next: &[public("next")],
    };
    let in_use = Err(DidWebvhWriteError::KeyInUse);
    assert_eq!(log.finish(&store, MAKER, &key("update"), now()), in_use);
    assert_eq!(log.update_keys(&store, MAKER, &keys, now()), in_use);
    let shared = [public("update")];
    assert_eq!(log.withdraw(&shared, &store, MAKER, &keys, now()), Ok(()));
}
