//! Writing a log: a DID's whole life, who can change it, and what cannot be written.

use chrono::Duration;
use dpp_crypto::jws::{KeyAlgorithm, PublicKey};
use dpp_crypto::keystore::{KeyBackend, KeyEntry, MemoryKeyStore, SignError};
use serde_json::json;

use super::super::{
    DidWebvhChangeKeys, DidWebvhError, DidWebvhLog, DidWebvhWriteError, LogEntryError,
};
use super::common::{Log, key, multihash, multikey, now};
use super::maker::{MAKER, days, passport, public, refused, started, store, verifies};
use crate::did_builder::DidWebUrlError;

#[test]
fn passports_verify_through_a_new_key_a_move_and_the_end() {
    let store = store();
    let mut log = started(&store);
    let first = passport(&log, &store);
    assert!(verifies(&log, &first));
    let code = log.did().split(':').nth(2).expect("a code").to_owned();

    // A routine change of the key. The old one stays listed.
    store.rotate_key(MAKER).expect("a new key");
    let second = passport(&log, &store);
    assert!(!verifies(&log, &second), "not published yet");
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third"), public("spare")],
    };
    log.update_keys(&store, MAKER, &keys, days(100))
        .expect("a change");
    assert!(verifies(&log, &first) && verifies(&log, &second));

    // The maker has a new name.
    let keys = DidWebvhChangeKeys {
        signer: &key("third"),
        next: &[public("fourth")],
    };
    log.move_to("volta.example", &store, MAKER, &keys, days(200))
        .expect("a move");
    assert_eq!(log.did(), format!("did:webvh:{code}:volta.example"));
    let third = passport(&log, &store);

    // The maker stops.
    assert!(!log.history().is_finished());
    log.finish(&store, MAKER, &key("fourth"), days(300))
        .expect("an end");
    assert!(log.history().is_finished());
    for passport in [&first, &second, &third] {
        assert!(verifies(&log, passport));
    }
    let keys = DidWebvhChangeKeys {
        signer: &key("fourth"),
        next: &[public("fifth")],
    };
    let answer = log.update_keys(&store, MAKER, &keys, days(400));
    assert_eq!(answer, Err(refused(6, LogEntryError::UnauthorizedKey)));
}

/// Only a key the last entry announced can write the next one: not the key that signs
/// passports, not a change key that was used, not one the thief brings.
#[test]
fn a_thief_without_an_announced_key_changes_nothing() {
    let store = store();
    let mut log = started(&store);
    let before = log.clone();
    let theirs = MemoryKeyStore::new();
    theirs.generate_key(MAKER).expect("a key");
    let passport_key = store.load_key(MAKER).expect("the key");
    let makers = [passport_key.public_key()];
    for (who, signer, expected) in [
        (
            "a spent change key",
            &key("first"),
            refused(2, LogEntryError::UnannouncedKey),
        ),
        (
            "a key of their own",
            &key("thief"),
            refused(2, LogEntryError::UnannouncedKey),
        ),
        (
            "the passport key",
            &passport_key,
            DidWebvhWriteError::KeyInUse,
        ),
    ] {
        let keys = DidWebvhChangeKeys {
            signer,
            next: &[public("theirs")],
        };
        let expected = Err(expected);
        let answer = log.update_keys(&theirs, MAKER, &keys, days(100));
        assert_eq!(answer, expected, "{who}");
        let answer = log.withdraw(&makers, &theirs, MAKER, &keys, days(100));
        assert_eq!(answer, expected, "{who}");
        let answer = log.move_to("thief.example", &theirs, MAKER, &keys, days(100));
        assert_eq!(answer, expected, "{who}");
        let answer = log.finish(&theirs, MAKER, signer, days(100));
        assert_eq!(answer, expected, "{who}");
        assert_eq!(log, before, "{who}");
    }
}

/// A verifier takes a finished log as the last word on a key, so a log that can still change
/// must not pass for one.
#[test]
fn a_log_is_finished_only_when_no_key_may_change_it() {
    let next = json!([multihash(multikey("next").as_bytes())]);
    for (parameters, is_finished, why) in [
        (json!({}), false, "the key of the entry before may sign"),
        (
            json!({"updateKeys": [], "nextKeyHashes": next}),
            false,
            "the announced key may sign",
        ),
        (json!({"updateKeys": []}), true, "no key may sign"),
        (json!({"deactivated": true}), true, "it is deactivated"),
    ] {
        let log = Log::start().then(|draft| draft.parameters = parameters);
        let history = log.read().expect("a history");
        assert_eq!(history.is_finished(), is_finished, "{why}");
    }
    assert!(!Log::start().read().expect("a history").is_finished());
}

/// The other announced key is as good, so losing one is not the end. The one that was not
/// used can be announced again.
#[test]
fn a_spare_change_key_is_enough() {
    let store = store();
    let mut log = started(&store);
    let mut change = |signer: &KeyEntry, next: &[PublicKey], day| {
        let keys = DidWebvhChangeKeys { signer, next };
        log.update_keys(&store, MAKER, &keys, days(day))
    };
    assert_eq!(
        change(&key("second"), &[public("third"), public("spare")], 100),
        Ok(())
    );
    assert_eq!(change(&key("spare"), &[public("fourth")], 200), Ok(()));
    for spent in ["first", "second"] {
        let again = change(&key("fourth"), &[public("fifth"), public(spent)], 300);
        assert_eq!(again, Err(DidWebvhWriteError::KeyInUse), "{spent}");
    }
    let too_late = change(&key("third"), &[public("fifth")], 300);
    assert_eq!(too_late, Err(refused(4, LogEntryError::UnannouncedKey)));
}

#[test]
fn keys_that_would_not_protect_the_did_are_refused() {
    let store = store();
    let passport_key = store.load_key(MAKER).expect("the key");
    let other = MemoryKeyStore::new();
    let p256 = other.generate_key_with("p256", KeyAlgorithm::EcdsaP256);
    let p256 = p256.expect("a key");
    let start = |signer: &KeyEntry, next: &[PublicKey]| {
        let keys = DidWebvhChangeKeys { signer, next };
        DidWebvhLog::start("acme.example", &store, MAKER, &keys, days(0)).map(|_| ())
    };
    let (first, next) = (key("first"), public("next"));
    assert_eq!(
        start(&first, std::slice::from_ref(&next)),
        Ok(()),
        "the control"
    );

    use DidWebvhWriteError::{KeyInUse, NoNextKey, NotEd25519};
    for (why, signer, announced, expected) in [
        ("none announced", &first, vec![], NoNextKey),
        (
            "the same key again",
            &first,
            vec![first.public_key()],
            KeyInUse,
        ),
        (
            "the same beside another",
            &first,
            vec![next.clone(), first.public_key()],
            KeyInUse,
        ),
        (
            "a passport key next",
            &first,
            vec![passport_key.public_key()],
            KeyInUse,
        ),
        (
            "a passport key now",
            &passport_key,
            vec![next.clone()],
            KeyInUse,
        ),
        (
            "another kind of key next",
            &first,
            vec![p256.public_key()],
            NotEd25519,
        ),
        (
            "another kind of key now",
            &p256,
            vec![next.clone()],
            NotEd25519,
        ),
    ] {
        assert_eq!(start(signer, &announced), Err(expected), "{why}");
    }
}

/// The same log can be spelled another way, and its keys are the same.
#[test]
fn a_spent_key_is_known_however_the_log_spells_it() {
    let store = store();
    let log = started(&store);
    let spelled = log.text().replace("\"z6Mk", "\"\\u007a6Mk");
    assert_ne!(spelled, log.text());
    let mut log = DidWebvhLog::open(log.did(), &spelled, now()).expect("the same log");
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("first")],
    };
    let answer = log.update_keys(&store, MAKER, &keys, days(100));
    assert_eq!(answer, Err(DidWebvhWriteError::KeyInUse));
}

/// The keys that sign passports may be of any kind.
#[test]
fn passports_may_be_signed_with_an_ec_key() {
    let store = MemoryKeyStore::new();
    store
        .generate_key_with(MAKER, KeyAlgorithm::EcdsaP256)
        .expect("a key");
    let log = started(&store);
    assert!(verifies(&log, &passport(&log, &store)));
}

#[test]
fn a_change_that_cannot_be_made_leaves_the_log_as_it_was() {
    let store = store();
    let mut log = started(&store);
    let before = log.clone();
    let (second, next) = (key("second"), [public("third")]);
    let keys = DidWebvhChangeKeys {
        signer: &second,
        next: &next,
    };
    let same = log.move_to("acme.example", &store, MAKER, &keys, days(100));
    assert_eq!(same, Err(DidWebvhWriteError::SameAddress));
    let nowhere = log.move_to("localhost", &store, MAKER, &keys, days(100));
    let address = DidWebvhError::Address(DidWebUrlError::InvalidHost);
    assert_eq!(nowhere, Err(DidWebvhWriteError::Refused(address)));
    // A clock that is behind the last entry by as much as a reader allows, and no more.
    let clock_behind = days(0) - Duration::minutes(5);
    let too_early = log.update_keys(&store, MAKER, &keys, clock_behind);
    assert_eq!(too_early, Err(refused(2, LogEntryError::VersionTime)));
    let no_key = log.update_keys(&store, "somebody", &keys, days(100));
    assert!(matches!(no_key, Err(DidWebvhWriteError::DocumentKeys(_))));

    let revoked = MemoryKeyStore::new();
    let signer = revoked.generate_key("change").expect("a key");
    revoked.revoke_and_rotate("change").expect("a new key");
    let keys = DidWebvhChangeKeys {
        signer: &signer,
        next: &next,
    };
    let answer = log.update_keys(&store, MAKER, &keys, days(100));
    let is_revoked = matches!(answer, Err(DidWebvhWriteError::Sign(SignError::Revoked(_))));
    assert!(is_revoked, "{answer:?}");
    assert_eq!(log, before);
}

/// An entry states whole seconds, and each has to be later than the one before. A maker who
/// changes a key and ends the log at once does not have to wait.
#[test]
fn changes_within_one_second_follow_each_other() {
    let store = store();
    let mut log = started(&store);
    let in_ms = |ms| days(0) + Duration::milliseconds(ms);
    store.rotate_key(MAKER).expect("a new key");
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    log.update_keys(&store, MAKER, &keys, in_ms(900))
        .expect("a change");
    log.finish(&store, MAKER, &key("third"), in_ms(950))
        .expect("an end");
    let versions = log.history().versions().iter();
    let times: Vec<_> = versions.map(|version| version.version_time).collect();
    assert_eq!(times, [0, 1000, 2000, 3000].map(in_ms));
}

/// The clock of the maker ran a year ahead. No reader accepts the log, and the maker cannot
/// take it up either. The entry is taken off, and the same key makes the change again.
#[test]
fn an_entry_dated_ahead_is_taken_off_and_made_again() {
    let store = store();
    let log = started(&store);
    let before = passport(&log, &store);
    store.rotate_key(MAKER).expect("a new key");
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    let mut ahead = log.clone();
    ahead
        .update_keys(&store, MAKER, &keys, now() + Duration::days(365))
        .expect("a change");
    let taken_up = DidWebvhLog::open(log.did(), ahead.text(), now());
    assert_eq!(taken_up, Err(refused(2, LogEntryError::VersionTime)));

    let entries: Vec<_> = ahead.text().split_inclusive('\n').collect();
    let mut again = DidWebvhLog::open(log.did(), entries[0], now()).expect("the log before");
    assert_eq!(again, log);
    again
        .update_keys(&store, MAKER, &keys, now())
        .expect("the change");
    assert!(verifies(&again, &before));
    assert!(verifies(&again, &passport(&again, &store)));
}

/// Ending a log adds two entries, so without the last one it still holds one that is dated ahead.
/// The way back is the log as it was before.
#[test]
fn an_end_dated_ahead_is_made_again_from_the_log_before() {
    let store = store();
    let log = started(&store);
    let mut ahead = log.clone();
    ahead
        .finish(&store, MAKER, &key("second"), now() + Duration::days(365))
        .expect("an end");
    let entries: Vec<_> = ahead.text().split_inclusive('\n').collect();
    assert_eq!(entries.len(), 3);
    let without_the_last = DidWebvhLog::open(log.did(), &entries[..2].concat(), now());
    let still_ahead = refused(2, LogEntryError::VersionTime);
    assert_eq!(without_the_last, Err(still_ahead));

    let mut again = DidWebvhLog::open(log.did(), log.text(), now()).expect("the log before");
    again
        .finish(&store, MAKER, &key("second"), now())
        .expect("the end");
    assert!(again.history().is_finished());
    assert!(verifies(&again, &passport(&log, &store)));
}

#[test]
fn a_did_remembers_every_address_it_had() {
    let store = store();
    let mut log = started(&store);
    let acme = log.did().to_owned();
    let volta = acme.replace("acme", "volta");
    let mut last = key("second");
    for (turn, address, aliases) in [
        (1, "volta.example", json!([acme])),
        (2, "volta.example:makers:acme", json!([acme, volta])),
        (
            3,
            "acme.example",
            json!([volta, format!("{volta}:makers:acme")]),
        ),
    ] {
        let name = format!("change-{turn}");
        let keys = DidWebvhChangeKeys {
            signer: &last,
            next: &[public(&name)],
        };
        let moved = log.move_to(address, &store, MAKER, &keys, days(turn * 100));
        assert_eq!(moved, Ok(()), "{address}");
        let document = &log.history().current().expect("a version").document;
        assert_eq!(document["alsoKnownAs"], aliases, "{address}");
        last = key(&name);
    }
    assert_eq!(log.did(), acme);
}

#[test]
fn a_stored_log_is_taken_up_where_it_was() {
    let store = store();
    let log = started(&store);
    let stored = log.text().trim_end();
    let mut again = DidWebvhLog::open(log.did(), stored, now()).expect("a log");
    assert_eq!(again, log);
    let keys = DidWebvhChangeKeys {
        signer: &key("second"),
        next: &[public("third")],
    };
    assert_eq!(again.update_keys(&store, MAKER, &keys, days(100)), Ok(()));
    assert!(again.text().starts_with(log.text()));

    let edited = log.text().replace("acme", "volta");
    assert!(DidWebvhLog::open(log.did(), &edited, now()).is_err());
}
