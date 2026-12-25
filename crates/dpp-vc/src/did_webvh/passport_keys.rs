//! The keys for passports: those a key backend has, and those the next entry lists.

use std::collections::BTreeSet;

use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::KeyBackend;
use serde_json::Value;

use super::{DidWebvhVersion, DidWebvhWriteError};
use crate::did_builder::document_of;

/// The keys a key backend has under one id, all of them read at one moment.
#[derive(Default)]
pub(super) struct PassportKeys {
    /// The key that signs now, unless it is revoked.
    current: Option<PublicKey>,
    /// The ones before it that are not revoked, the oldest first.
    archived: Vec<PublicKey>,
    revoked: Vec<PublicKey>,
}

impl PassportKeys {
    pub(super) fn read(store: &dyn KeyBackend, key_id: &str) -> Result<Self, DidWebvhWriteError> {
        let failed = DidWebvhWriteError::DocumentKeys;
        let keys = store.public_keys(key_id);
        let (current, archived) =
            keys.ok_or_else(|| failed(format!("no key found for {key_id}")))?;
        let mut read = Self::default();
        for (is_current, record) in
            std::iter::once((true, &current)).chain(archived.iter().map(|record| (false, record)))
        {
            let key = record.public_key().map_err(|e| failed(e.to_string()))?;
            match (record.revoked, is_current) {
                (true, _) => read.revoked.push(key),
                (false, true) => read.current = Some(key),
                (false, false) => read.archived.push(key),
            }
        }
        Ok(read)
    }

    /// Whether the backend has `key`, revoked or not.
    pub(super) fn has(&self, key: &PublicKey) -> bool {
        let mut keys = self
            .current
            .iter()
            .chain(&self.archived)
            .chain(&self.revoked);
        keys.any(|known| known == key)
    }

    /// These keys, as the first entry lists them.
    pub(super) fn first(self) -> Listed {
        Listed {
            current: self.current,
            others: self.archived,
        }
    }

    /// What the next entry lists, after those that list `before`.
    ///
    /// The keys of the backend, and every key the last entry lists, unless the backend has it
    /// revoked or it is in `withdrawn`. So a key is not lost with the backend that held it. A
    /// key an earlier entry withdrew does not come back with an old copy of a backend.
    pub(super) fn after(
        &self,
        before: &[Listed],
        withdrawn: &[PublicKey],
    ) -> Result<Listed, DidWebvhWriteError> {
        let is_listed = |key: &PublicKey| before.last().is_some_and(|last| last.has(key));
        let is_current = |key: &PublicKey| self.current.as_ref() == Some(key);
        if !withdrawn
            .iter()
            .all(|key| is_listed(key) && !is_current(key))
        {
            return Err(DidWebvhWriteError::CannotWithdraw);
        }
        let was_withdrawn =
            |key: &PublicKey| !is_listed(key) && before.iter().any(|listed| listed.has(key));
        if self.current.as_ref().is_some_and(was_withdrawn) {
            return Err(DidWebvhWriteError::KeyWithdrawn);
        }
        let valid = self.archived.iter().filter(|key| !was_withdrawn(key));
        let unknown = before.last().into_iter().flat_map(Listed::keys);
        let others = valid.chain(unknown.filter(|key| !self.has(key)));
        let others = others.filter(|key| !withdrawn.contains(key));
        Ok(Listed {
            current: self.current.clone(),
            others: others.cloned().collect(),
        })
    }
}

/// The keys one entry lists.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Listed {
    /// The one that signed passports then, if it was not revoked.
    current: Option<PublicKey>,
    others: Vec<PublicKey>,
}

impl Listed {
    /// The keys `version` lists, if this library would write its document.
    pub(super) fn in_version(version: &DidWebvhVersion) -> Option<Self> {
        let document = &version.document;
        let methods = document.get("verificationMethod").and_then(Value::as_array);
        let methods = methods.into_iter().flatten();
        let mut keys = methods.map(|method| PublicKey::from_jwk(method.get("publicKeyJwk")?));
        // The current key comes first, and `authentication` is there for it alone.
        let current = match document.get("authentication") {
            Some(_) => Some(keys.next()??),
            None => None,
        };
        let others = keys.collect::<Option<Vec<_>>>()?;
        let listed = Self { current, others };
        let aliases = document.get("alsoKnownAs").and_then(Value::as_array);
        let own = listed.document(version.did(), aliases.cloned().unwrap_or_default());
        (own == *document).then_some(listed)
    }

    /// Whether an entry lists a key again that one before it had withdrawn.
    pub(super) fn has_returned_key(entries: &[Self]) -> bool {
        let mut seen = BTreeSet::new();
        let mut last = BTreeSet::new();
        entries.iter().any(|entry| {
            let keys: BTreeSet<_> = entry.keys().map(PublicKey::multikey).collect();
            let has_returned = keys.difference(&last).any(|key| seen.contains(key));
            seen.extend(keys.iter().cloned());
            last = keys;
            has_returned
        })
    }

    pub(super) fn keys(&self) -> impl Iterator<Item = &PublicKey> {
        self.current.iter().chain(&self.others)
    }

    pub(super) fn has(&self, key: &PublicKey) -> bool {
        self.keys().any(|listed| listed == key)
    }

    /// The document of `did` that lists these keys.
    pub(super) fn document(&self, did: &str, aliases: Vec<Value>) -> Value {
        let mut document = document_of(did, self.current.as_ref(), &self.others);
        if !aliases.is_empty() {
            document["alsoKnownAs"] = Value::Array(aliases);
        }
        document
    }
}
