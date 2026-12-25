//! The exact text of a log this crate writes.
//!
//! The same keys and times give the same text, so `written-here.jsonl` holds what other
//! programs were asked to read: `didwebvh-rs` 0.11.1 and `didwebvh-ts` 3.2.1 accept it. If
//! this fails, the text has changed, and they have to be asked again before the file is.

use dpp_crypto::jws::KeyAlgorithm;
use dpp_crypto::keystore::{KeyBackend, KeyEntry, PublicKeyInfo};

use super::super::{DidWebvhChangeKeys, DidWebvhLog};
use super::common::key;

/// The passport keys called by these names: the current one, then the archived ones.
struct FixedKeys(Vec<&'static str>);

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

/// A start, a new passport key, a move and the end.
pub(super) fn whole_life() -> DidWebvhLog {
    let at = |day: &str| format!("{day}T12:00:00Z").parse().expect("a time");
    let public = |name| key(name).public_key();
    let keys = DidWebvhChangeKeys {
        signer: &key("change-0"),
        next: &[public("change-1"), public("spare")],
    };
    let one = FixedKeys(vec!["passport-1"]);
    let mut log =
        DidWebvhLog::start("acme.example", &one, "maker", &keys, at("2024-03-01")).expect("a log");
    let two = FixedKeys(vec!["passport-2", "passport-1"]);
    let keys = DidWebvhChangeKeys {
        signer: &key("change-1"),
        next: &[public("change-2"), public("spare")],
    };
    log.update_keys(&two, "maker", &keys, at("2025-06-01"))
        .expect("a change");
    let keys = DidWebvhChangeKeys {
        signer: &key("spare"),
        next: &[public("change-3")],
    };
    log.move_to(
        "volta.example:makers:acme",
        &two,
        "maker",
        &keys,
        at("2026-05-01"),
    )
    .expect("a move");
    log.finish(&two, "maker", &key("change-3"), at("2026-12-01"))
        .expect("an end");
    log
}

#[test]
fn the_text_is_the_one_other_programs_read() {
    assert_eq!(
        whole_life().text(),
        include_str!("fixtures/written-here.jsonl")
    );
}
