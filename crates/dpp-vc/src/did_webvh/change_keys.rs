//! The keys that change a log, and the rules that keep them apart from the others.

use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::KeyEntry;
use serde_json::{Map, Value, json};

use super::DidWebvhWriteError;
use super::entry::key_hash;
use super::log::change_key;

/// Who signs a change of a [`DidWebvhLog`](super::DidWebvhLog), and who may sign the next.
///
/// An entry announces the keys for the next one by their hash, so nobody learns them from
/// the log, and nobody else can write the next entry. A thief on the machine that signs
/// passports can sign passports until the key is revoked, and cannot touch the DID.
#[derive(Clone, Copy)]
pub struct DidWebvhChangeKeys<'a> {
    /// The key that signs this change: one the entry before announced. It is spent then.
    pub signer: &'a KeyEntry,
    /// The keys announced for the next change. **Any one of them is enough to sign it.**
    ///
    /// Announce two and keep them in different places. If all of them are lost, the DID can never
    /// change again: passports keep verifying, and a stolen passport key can no longer be
    /// withdrawn. If one is stolen, the thief can take over the DID, so a second copy
    /// needs as safe a place as the first. A key that was announced and not used can be
    /// announced again.
    pub next: &'a [PublicKey],
}

impl DidWebvhChangeKeys<'_> {
    /// The settings of an entry with these keys. `is_for_passports` tells whether a key is or
    /// was one for passports, and `is_spent` whether it has signed a change.
    pub(super) fn parameters(
        &self,
        is_for_passports: impl Fn(&PublicKey) -> bool,
        is_spent: impl Fn(&PublicKey) -> bool,
    ) -> Result<Map<String, Value>, DidWebvhWriteError> {
        if self.next.is_empty() {
            return Err(DidWebvhWriteError::NoNextKey);
        }
        let signer = self.signer.public_key();
        let is_in_use = |key: &PublicKey| *key == signer || is_for_passports(key) || is_spent(key);
        if is_for_passports(&signer) || self.next.iter().any(is_in_use) {
            return Err(DidWebvhWriteError::KeyInUse);
        }
        let hashes = self.next.iter();
        let hashes = hashes.map(|key| Ok(key_hash(&change_key(key)?)));
        let hashes = hashes.collect::<Result<Vec<_>, DidWebvhWriteError>>()?;
        Ok([
            ("updateKeys".to_owned(), json!([change_key(&signer)?])),
            ("nextKeyHashes".to_owned(), json!(hashes)),
        ]
        .into_iter()
        .collect())
    }
}
