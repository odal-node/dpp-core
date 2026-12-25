//! A maker with a computer that signs passports, and a log.

use chrono::{DateTime, Duration, Utc};
use dpp_crypto::jws::{KeyAlgorithm, PublicKey, signer::sign_typed_with};
use dpp_crypto::keystore::{KeyBackend, KeyEntry, MemoryKeyStore, PublicKeyInfo};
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
pub(super) fn started(store: &dyn KeyBackend) -> DidWebvhLog {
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

/// A passport signed with the key called `name`.
pub(super) fn passport_by(log: &DidWebvhLog, name: &str) -> String {
    let kid = format!("{}#{}", log.did(), public(name).thumbprint_uri());
    sign_typed_with(
        &key(name),
        &json!({"product": "a battery"}),
        &kid,
        None,
        None,
    )
    .expect("a token")
}

/// The passport keys called by these names: the current one, then the archived ones.
pub(super) struct FixedKeys(pub(super) Vec<&'static str>);

impl KeyBackend for FixedKeys {
    fn public_key(&self, _: &str) -> Option<PublicKeyInfo> {
        let current = key(self.0[0]).public_key();
        Some(PublicKeyInfo::new(&current, false))
    }

    fn archived_public_keys(&self, _: &str) -> Vec<PublicKeyInfo> {
        let archived = self.0[1..].iter();
        let info = |name: &&str| PublicKeyInfo::new(&key(name).public_key(), false);
        archived.map(info).collect()
    }

    fn load_key(&self, _: &str) -> anyhow::Result<KeyEntry> {
        anyhow::bail!("only public keys are asked for")
    }

    fn list(&self) -> anyhow::Result<Vec<(String, PublicKeyInfo)>> {
        anyhow::bail!("only public keys are asked for")
    }

    fn generate_key_with(&self, _: &str, _: KeyAlgorithm) -> anyhow::Result<KeyEntry> {
        anyhow::bail!("only public keys are asked for")
    }

    fn rotate(&self, _: &str, _: bool, _: Option<KeyAlgorithm>) -> anyhow::Result<KeyEntry> {
        anyhow::bail!("only public keys are asked for")
    }
}
