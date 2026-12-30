//! Writing a log: the first entry, and every change after it.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use dpp_crypto::jws::{KeyAlgorithm, PublicKey};
use dpp_crypto::keystore::{KeyBackend, KeyEntry};
use serde_json::{Map, Value, json};

use super::entry::{SCID_PLACEHOLDER, version_id, with_scid};
use super::identifier::PREFIX;
use super::passport_keys::{Listed, PassportKeys};
use super::{DidWebvhError, DidWebvhHistory, DidWebvhVersion, DidWebvhWriteError, LogEntryError};
use super::{change_keys::DidWebvhChangeKeys, proof};

/// The log of a `did:webvh` DID, for the one who controls it.
///
/// Every change adds an entry and leaves those before it as they are. Before a change is
/// kept, the whole log is read by [`DidWebvhHistory::read`], so this is always a log that
/// a verifier accepts, and a change that fails leaves it as it was.
///
/// # What the caller does
///
/// This does no I/O. In this order, so that a crash in between loses nothing:
///
/// 1. Fetch the log you published and compare it with the one you stored. If it goes on where
///    yours ends, [`open`](Self::open) that one. A log restored from an old copy looks whole,
///    and a key withdrawn since then would be good again after the next change.
/// 2. Compare the clock with another one. Readers allow a few minutes at most. An entry dated
///    further ahead makes them refuse the whole log, and every passport with it, until its time
///    has nearly come.
/// 3. Make the keys for the change after this one and store them, apart from this machine.
/// 4. Make the change here.
/// 5. Store [`text`](Self::text). A log that is lost cannot be written again, and two
///    different entries with the same number show readers two histories.
/// 6. Publish it at [`did_webvh_log_url`](super::did_webvh_log_url), and read it back from there.
///
/// Until step 6 is done, keep the log as it was before the change, and the change key that signed.
/// If the clock was ahead after all, go back to that log and make the change again with the same
/// key. Taking the last entry off is not enough after [`finish`](Self::finish), which adds two.
///
/// # The two kinds of key
///
/// The keys in `store` sign passports, every day, on a machine that is connected. The
/// document lists them, as [`build_did_document`](crate::build_did_document) does: the current one,
/// and the archived ones that are not revoked. The [change keys](DidWebvhChangeKeys) sign
/// entries of this log and nothing else, and wait somewhere safe in between.
///
/// **A passport key that is listed stays listed until it is withdrawn**, because every
/// passport it signed stops verifying then. `store` withdraws a key by revoking it.
/// [`withdraw`](Self::withdraw) does it for a key `store` has never had, or has no longer.
/// So a maker whose computer broke goes on with a new `store`, and loses no passport.
#[derive(Debug, Clone, PartialEq)]
pub struct DidWebvhLog {
    text: String,
    history: DidWebvhHistory,
    /// The last version in `history`.
    last: DidWebvhVersion,
    /// The keys for passports that each version lists.
    listed: Vec<Listed>,
}

impl DidWebvhLog {
    /// Start the log of a new DID at `address`, with the keys `store` has under `key_id`.
    ///
    /// `address` is written as in the DID: `example.com`, `example.com%3A3000` or
    /// `example.com:makers:anna`. The DID may move to another one later, which is something only
    /// the first entry can allow.
    ///
    /// `keys.signer` signs this entry and never another, so it can be thrown away once the log
    /// is published and read back.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`].
    pub fn start(
        address: &str,
        store: &dyn KeyBackend,
        key_id: &str,
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<Self, DidWebvhWriteError> {
        let did = format!("{PREFIX}{SCID_PLACEHOLDER}:{address}");
        let passport_keys = PassportKeys::read(store, key_id)?;
        let mut parameters = keys.parameters(|key| passport_keys.has(key), |_| false)?;
        let document = passport_keys.first().document(&did, Vec::new());
        parameters.insert("method".to_owned(), json!("did:webvh:1.0"));
        parameters.insert("scid".to_owned(), json!(SCID_PLACEHOLDER));
        parameters.insert("portable".to_owned(), json!(true));
        let entry = content(SCID_PLACEHOLDER, now, parameters, document);
        let no_form = DidWebvhError::Entry {
            number: 1,
            reason: LogEntryError::NotAnEntry,
        };
        let (scid, entry) = with_scid(&entry).ok_or(no_form)?;
        let did = format!("{PREFIX}{scid}:{address}");
        let mut text = String::new();
        append(&mut text, 1, &scid, entry, keys.signer, now)?;
        Self::open(&did, &text, now)
    }

    /// Take up a log that was stored, to change it. It is checked as a verifier would.
    ///
    /// Only a log that this library wrote is taken up. Another program can say more about a
    /// key than is said here, use one key for passports and for changes, or list a key again
    /// that was withdrawn, and the next entry would lose the one or rely on the others.
    /// [`DidWebvhHistory::read`] reads any log.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError::Refused`] or [`DidWebvhWriteError::AnotherProgram`].
    pub fn open(did: &str, text: &str, now: DateTime<Utc>) -> Result<Self, DidWebvhWriteError> {
        let history = DidWebvhHistory::read(did, text, now)?;
        let last = history.versions().last().cloned();
        let last = last.ok_or(DidWebvhError::EmptyLog)?;
        let listed = history.versions().iter().map(Listed::in_version);
        let listed = listed.collect::<Option<Vec<_>>>();
        let listed = listed.ok_or(DidWebvhWriteError::AnotherProgram)?;
        let is_shared = |key: &PublicKey| history.has_change_key(key);
        let shares_a_key = listed.iter().any(|listed| listed.keys().any(is_shared));
        if shares_a_key || Listed::has_returned_key(&listed) || !history.has_single_use_keys() {
            return Err(DidWebvhWriteError::AnotherProgram);
        }
        let mut text = text.to_owned();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Ok(Self {
            text,
            history,
            last,
            listed,
        })
    }

    /// The log as it is stored and published, the content of `did.jsonl`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// What a verifier reads in it.
    #[must_use]
    pub fn history(&self) -> &DidWebvhHistory {
        &self.history
    }

    /// The DID, with the address it has now. A key signs under it with the `kid`
    /// `{did}#{thumbprint URI}`.
    #[must_use]
    pub fn did(&self) -> &str {
        self.last.did()
    }

    /// Bring the document in line with `store`: after a rotation it lists the new key as
    /// well, after a revocation no longer the old one.
    ///
    /// A signature by a key that is no longer listed stops verifying, whenever it was made. A
    /// listed key that `store` has no record of stays listed. If the backend before `store`
    /// had revoked one and that was never published, name it in [`withdraw`](Self::withdraw).
    ///
    /// The entry is dated `now`, or one second after the entry before if that is later. So
    /// after quick changes the last one can be dated a few seconds ahead. Publish it when that
    /// time has come, since a verifier may refuse it until then.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`].
    pub fn update_keys(
        &mut self,
        store: &dyn KeyBackend,
        key_id: &str,
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let did = self.did().to_owned();
        self.publish(&did, store, key_id, &[], keys, now)
    }

    /// Withdraw the keys in `stolen`, which `store` cannot revoke: they were on a computer that
    /// is gone, or they are older keys of `store`, which revokes only its current one. The
    /// rest is as in [`update_keys`](Self::update_keys).
    ///
    /// Every passport they signed stops verifying, the genuine ones too. For a key that is
    /// lost and that nobody else can have, this is not needed. What they sign from now on does
    /// not verify either, and `store` does not stop that: a
    /// [`KeyEntry`](dpp_crypto::keystore::KeyEntry) of an older key goes on signing, so load
    /// the current one again wherever passports are signed.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`], [`CannotWithdraw`](DidWebvhWriteError::CannotWithdraw) for a
    /// key that is not listed, or that `store` signs with now.
    pub fn withdraw(
        &mut self,
        stolen: &[PublicKey],
        store: &dyn KeyBackend,
        key_id: &str,
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let did = self.did().to_owned();
        self.publish(&did, store, key_id, stolen, keys, now)
    }

    /// Move the DID to `address`, written as for [`Self::start`]. Its code stays the same.
    ///
    /// Publish the log at the new address. For as long as the old one is yours, publish it
    /// there too, or redirect: a passport signed before names the old one.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`].
    pub fn move_to(
        &mut self,
        address: &str,
        store: &dyn KeyBackend,
        key_id: &str,
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let code = self.did().split(':').nth(2).unwrap_or_default();
        let did = format!("{PREFIX}{code}:{address}");
        if did == self.did() {
            return Err(DidWebvhWriteError::SameAddress);
        }
        self.publish(&did, store, key_id, &[], keys, now)
    }

    /// End the log. Nobody can change it after this, and every passport signed by a key it
    /// still lists keeps verifying.
    ///
    /// For a maker who stops. The last document is in line with `store`, as after
    /// [`update_keys`](Self::update_keys), so a key that was revoked and not yet withdrawn
    /// here is not listed for ever. **Destroy the keys that sign passports before you publish
    /// this**: one that is stolen later can never be withdrawn. Read the
    /// last document before you publish it, to see that a key you meant to withdraw is gone:
    /// a rotation just before a revocation makes `store` revoke the newer key. Keep the log
    /// as it was before until this one is published. If a key has to be revoked in between,
    /// throw this one away, take up the other, and finish that.
    ///
    /// A verifier sees that nothing can follow
    /// ([`is_finished`](DidWebvhHistory::is_finished)). The method's other way to end a DID,
    /// `deactivated`, is not offered: it takes the document away, and with it every passport
    /// ever signed.
    ///
    /// It adds two entries, because a log that announces its keys has to stop announcing
    /// first. `signer` signs both. The first is dated one second before `now`, since times
    /// have to grow.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`].
    pub fn finish(
        &mut self,
        store: &dyn KeyBackend,
        key_id: &str,
        signer: &KeyEntry,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let passport_keys = PassportKeys::read(store, key_id)?;
        let document = self.document(self.did(), &passport_keys, &[])?;
        let last_key = signer.public_key();
        if self.is_for_passports(&passport_keys, &last_key) {
            return Err(DidWebvhWriteError::KeyInUse);
        }
        let last_key = change_key(&last_key)?;
        let stop_announcing = json!({"updateKeys": [last_key], "nextKeyHashes": []});
        let second_before = now - Duration::seconds(1);
        let nobody = json!({"updateKeys": []});
        let entries = [
            (stop_announcing, document.clone(), second_before),
            (nobody, document, now),
        ];
        *self = self.with(entries, signer, now)?;
        Ok(())
    }

    /// An entry whose document has the DID `did` and is in line with `store`.
    fn publish(
        &mut self,
        did: &str,
        store: &dyn KeyBackend,
        key_id: &str,
        withdrawn: &[PublicKey],
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let passport_keys = PassportKeys::read(store, key_id)?;
        let document = self.document(did, &passport_keys, withdrawn)?;
        let parameters = keys.parameters(
            |key| self.is_for_passports(&passport_keys, key),
            |key| self.history.has_spent(key),
        )?;
        let entry = (Value::Object(parameters), document, now);
        *self = self.with([entry], keys.signer, now)?;
        Ok(())
    }

    /// The document of `did` in the next entry.
    fn document(
        &self,
        did: &str,
        passport_keys: &PassportKeys,
        withdrawn: &[PublicKey],
    ) -> Result<Value, DidWebvhWriteError> {
        let listed = passport_keys.after(&self.listed, withdrawn)?;
        if listed.keys().any(|key| self.history.has_change_key(key)) {
            return Err(DidWebvhWriteError::KeyInUse);
        }
        // Every address it had, and not the one it has.
        let aliases = self.last.document.get("alsoKnownAs");
        let aliases = aliases.and_then(Value::as_array).cloned();
        let mut aliases = aliases.unwrap_or_default();
        aliases.push(json!(self.did()));
        aliases.retain(|alias| alias != did);
        Ok(listed.document(did, aliases))
    }

    /// Whether `key` is or was one for passports, by this log or by the key backend.
    fn is_for_passports(&self, passport_keys: &PassportKeys, key: &PublicKey) -> bool {
        passport_keys.has(key) || self.listed.iter().any(|listed| listed.has(key))
    }

    /// This log with more entries, each with its settings, its document and its time, which
    /// is put off until one second after the entry before. It is read once they are all there.
    fn with<const N: usize>(
        &self,
        entries: [(Value, Value, DateTime<Utc>); N],
        signer: &KeyEntry,
        now: DateTime<Utc>,
    ) -> Result<Self, DidWebvhWriteError> {
        let mut text = self.text.clone();
        let mut before = self.last.version_id.clone();
        let mut did = self.did().to_owned();
        let mut number = self.history.versions().len();
        let mut last_time = self.last.version_time;
        for (parameters, document, time) in entries {
            number += 1;
            let time = time.max(last_time + Duration::seconds(1));
            last_time = time;
            document["id"]
                .as_str()
                .unwrap_or_default()
                .clone_into(&mut did);
            let entry = content(&before, time, parameters, document);
            before = append(&mut text, number, &before, entry, signer, time)?;
        }
        Self::open(&did, &text, now)
    }
}

/// The time as an entry states it: UTC, to the second.
fn stated(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// An entry before it is hashed and signed.
fn content(
    before: &str,
    now: DateTime<Utc>,
    parameters: impl Into<Value>,
    document: Value,
) -> Map<String, Value> {
    [
        ("versionId", json!(before)),
        ("versionTime", json!(stated(now))),
        ("parameters", parameters.into()),
        ("state", document),
    ]
    .map(|(name, value)| (name.to_owned(), value))
    .into_iter()
    .collect()
}

/// Hash and sign `entry`, add it to `text`, and return its `versionId`.
fn append(
    text: &mut String,
    number: usize,
    before: &str,
    mut entry: Map<String, Value>,
    signer: &KeyEntry,
    now: DateTime<Utc>,
) -> Result<String, DidWebvhWriteError> {
    let id = version_id(&entry, number, before);
    let id = id.map_err(|reason| DidWebvhError::Entry { number, reason })?;
    entry.insert("versionId".to_owned(), json!(id));
    let proof = proof::create(signer, &entry, &stated(now))?;
    entry.insert("proof".to_owned(), json!([proof]));
    text.push_str(&Value::Object(entry).to_string());
    text.push('\n');
    Ok(id)
}

/// `key` as a log writes it, if it may sign one.
pub(super) fn change_key(key: &PublicKey) -> Result<String, DidWebvhWriteError> {
    if key.algorithm() == KeyAlgorithm::Ed25519 {
        Ok(key.multikey())
    } else {
        Err(DidWebvhWriteError::NotEd25519)
    }
}
