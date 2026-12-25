//! A maker with a computer that signs passports, and a log.

use chrono::{DateTime, Duration, Utc};
use dpp_crypto::jws::{PublicKey, signer::sign_typed_with};
use dpp_crypto::keystore::{KeyBackend, MemoryKeyStore};
use serde_json::json;

use super::super::{
    DidWebvhChangeKeys, DidWebvhError, DidWebvhHistory, DidWebvhLog, DidWebvhWriteError,
    LogEntryError,
};
use super::common::{key, now};

pub(super) const MAKER: &str = "maker";

/// A store with a key that signs passports.
pub(super) fn store() -> MemoryKeyStore {
    let store = MemoryKeyStore::new();
    store.generate_key(MAKER).expect("a key");
    store
}

pub(super) fn public(name: &str) -> PublicKey {
    key(name).public_key()
}

pub(super) fn days(count: i64) -> DateTime<Utc> {
    now() - Duration::days(1000 - count)
}

/// A log at `acme.example` that announces the change keys called `second` and `spare`.
pub(super) fn started(store: &MemoryKeyStore) -> DidWebvhLog {
    let keys = DidWebvhChangeKeys {
        signer: &key("first"),
        next: &[public("second"), public("spare")],
    };
    DidWebvhLog::start("acme.example", store, MAKER, &keys, days(0)).expect("a log")
}

/// A passport signed today with the store's current key.
pub(super) fn passport(log: &DidWebvhLog, store: &MemoryKeyStore) -> String {
    let key = store.load_key(MAKER).expect("the key");
    let kid = format!("{}#{}", log.did(), key.public_key().thumbprint_uri());
    sign_typed_with(&key, &json!({"product": "a battery"}), &kid, None, None).expect("a token")
}

/// Whether somebody who fetched the log as it is now can verify `passport`.
pub(super) fn verifies(log: &DidWebvhLog, passport: &str) -> bool {
    let history = DidWebvhHistory::read(log.did(), log.text(), now()).expect("a valid log");
    assert_eq!(&history, log.history());
    let key = history.resolve_verification_key(passport);
    key.is_some_and(|key| dpp_crypto::jws::verify_jws(passport, &key).is_ok())
}

pub(super) fn refused(number: usize, reason: LogEntryError) -> DidWebvhWriteError {
    DidWebvhWriteError::Refused(DidWebvhError::Entry { number, reason })
}
