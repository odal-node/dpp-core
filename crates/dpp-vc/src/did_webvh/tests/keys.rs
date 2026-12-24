//! Which key a checked history gives for a signed token.

use dpp_crypto::jws::{signer::sign_typed_with, verify_jws};
use serde_json::json;

use super::super::DidWebvhHistory;
use super::common::{Log, document, key, now};

/// A token by the key called `name`, which it names under `did`.
fn token(did: &str, name: &str) -> String {
    let kid = format!("{did}#{name}");
    sign_typed_with(&key(name), &json!({"a": 1}), &kid, None, None).expect("a token")
}

#[test]
fn a_listed_key_is_found_and_a_withdrawn_one_is_not() {
    let start = Log::start();
    let (did, before) = (start.did.clone(), start.read().expect("a history"));
    let after = start.then(|draft| draft.document = document(&did, "second"));
    let after = after.read().expect("a history");
    let (first, second) = (token(&did, "first"), token(&did, "second"));

    let found = before.resolve_verification_key(&first).expect("the key");
    assert!(verify_jws(&first, &found).is_ok());
    assert_eq!(before.resolve_verification_key(&second), None);

    assert_eq!(after.resolve_verification_key(&first), None);
    assert!(after.resolve_verification_key(&second).is_some());
}

/// A passport signed before the maker moved names the key under the old address, and the
/// maker cannot sign it again for everybody who holds a copy.
#[test]
fn a_token_from_before_a_move_still_finds_its_key() {
    let start = Log::start();
    let old = start.did.clone();
    let moved = start.moved_to("volta.example");
    let new = old.replace("acme", "volta");
    let history = moved.read().expect("a history");
    assert_eq!(history.current().expect("a version").did(), new);

    for did in [&old, &new] {
        let token = token(did, "first");
        let found = history.resolve_verification_key(&token).expect("the key");
        assert!(verify_jws(&token, &found).is_ok(), "{did}");
    }
    let elsewhere = old.replace("acme", "elsewhere");
    let token = token(&elsewhere, "first");
    assert_eq!(history.resolve_verification_key(&token), None);
}

/// A document that has moved can still name something under the old address. A key it lists
/// there, and does not allow to sign passports, is not taken for the one that may.
#[test]
fn a_key_left_under_the_old_address_is_not_the_one_under_the_new() {
    let start = Log::start();
    let old = start.did.clone();
    let moved = start.moved_to("volta.example").then(|draft| {
        let mut left = document(&old, "left")["verificationMethod"][0].clone();
        left["id"] = json!(format!("{old}#first"));
        let methods = draft.document["verificationMethod"].as_array_mut();
        methods.expect("a list").insert(0, left);
    });
    let history = moved.read().expect("a history");
    let new = history.current().expect("a version").did();
    for did in [old.as_str(), new] {
        let token = token(did, "first");
        let found = history.resolve_verification_key(&token).expect("the key");
        assert!(verify_jws(&token, &found).is_ok(), "{did}");
    }
}

#[test]
fn a_deactivated_did_has_no_key() {
    let log = Log::start().then(|draft| draft.parameters = json!({"deactivated": true}));
    let history = log.read().expect("a history");
    assert!(history.is_deactivated());
    assert_eq!(
        history.resolve_verification_key(&token(&log.did, "first")),
        None
    );
}

/// Documented, and the reason a verdict from a copy needs a date: a thief supplies the log
/// as it was before the stolen key was withdrawn.
#[test]
fn a_shortened_log_is_valid_and_says_until_when() {
    let start = Log::start();
    let did = start.did.clone();
    let full = start.then(|draft| draft.document = document(&did, "second"));
    let text = full.text();
    let shortened = text.lines().next().expect("a line");

    let history = DidWebvhHistory::read(&did, shortened, now()).expect("a valid log");
    let current = history.current().expect("a version");
    assert_eq!(
        current.version_time.to_rfc3339(),
        "2024-03-01T12:00:00+00:00"
    );
    assert!(
        history
            .resolve_verification_key(&token(&did, "first"))
            .is_some()
    );
}
