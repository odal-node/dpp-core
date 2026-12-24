//! Writing a log: the first entry, and every change after it.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use dpp_crypto::jws::{KeyAlgorithm, PublicKey};
use dpp_crypto::keystore::{KeyBackend, KeyEntry};
use serde_json::{Map, Value, json};

use super::entry::{SCID_PLACEHOLDER, version_id, with_scid};
use super::identifier::PREFIX;
use super::{DidWebvhError, DidWebvhHistory, DidWebvhVersion, DidWebvhWriteError, LogEntryError};
use super::{change_keys::DidWebvhChangeKeys, proof};
use crate::did_builder::document_of;

/// The members of a document that this module writes.
const OWN_MEMBERS: [&str; 6] = [
    "@context",
    "id",
    "verificationMethod",
    "assertionMethod",
    "authentication",
    "alsoKnownAs",
];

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
/// 1. Make the keys for the change after this one and store them, apart from this machine.
/// 2. Make the change here.
/// 3. Store [`text`](Self::text). A log that is lost cannot be written again, and two
///    different entries with the same number show readers two histories.
/// 4. Publish it at [`did_webvh_log_url`](super::did_webvh_log_url).
///
/// # The two kinds of key
///
/// The keys in `store` sign passports, every day, on a machine that is connected. The
/// document lists them, as [`build_did_document`](crate::build_did_document) does: the current one,
/// and the archived ones that are not revoked. The [change keys](DidWebvhChangeKeys) sign
/// entries of this log and nothing else, and wait somewhere safe in between.
#[derive(Debug, Clone, PartialEq)]
pub struct DidWebvhLog {
    text: String,
    history: DidWebvhHistory,
}

impl DidWebvhLog {
    /// Start the log of a new DID at `address`, with the keys `store` has under `key_id`.
    ///
    /// `address` is written as in the DID: `example.com`, `example.com%3A3000` or
    /// `example.com:makers:anna`. The DID may move to another one later, which is something only
    /// the first entry can allow.
    ///
    /// `keys.signer` signs this entry and never another, so it can be thrown away after.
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
        let document = document(store, did, key_id)?;
        let mut parameters = keys.parameters(&document, "")?;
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
        append(String::new(), 1, &scid, entry, &did, keys.signer, now)
    }

    /// Take up a log that was stored, to change it. It is checked as a verifier would.
    ///
    /// # Errors
    ///
    /// [`DidWebvhError`].
    pub fn open(did: &str, text: &str, now: DateTime<Utc>) -> Result<Self, DidWebvhError> {
        let history = DidWebvhHistory::read(did, text, now)?;
        let mut text = text.to_owned();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Ok(Self { text, history })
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
        self.last().did()
    }

    /// List the keys `store` has now: after a rotation the new one as well, after a
    /// revocation no longer the old one.
    ///
    /// A signature by a key that is no longer listed stops verifying, whenever it was made.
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
        self.publish(did, store, key_id, keys, now)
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
        self.publish(did, store, key_id, keys, now)
    }

    /// End the log. Nobody can change it after this, and every passport signed by a key it
    /// lists keeps verifying.
    ///
    /// For a maker who stops. A copy of the log can then no longer be out of date, which
    /// [`DidWebvhHistory::is_finished`] tells a verifier. **Destroy the keys that sign
    /// passports first**: one that is stolen later can never be withdrawn. The method's other
    /// way to end a DID, `deactivated`, is not offered: it takes the document away, and with it
    /// every passport ever signed.
    ///
    /// It adds two entries, because a log that announces its keys has to stop announcing
    /// first. The first is dated one second before `now`, since times have to grow.
    ///
    /// # Errors
    ///
    /// [`DidWebvhWriteError`].
    pub fn finish(
        &mut self,
        signer: &KeyEntry,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let last_key = change_key(&signer.public_key())?;
        let document = self.last().document.clone();
        let stop_announcing = json!({"updateKeys": [last_key], "nextKeyHashes": []});
        let second_before = now - Duration::seconds(1);
        let nobody = json!({"updateKeys": []});
        *self = self
            .with(stop_announcing, document.clone(), signer, second_before)?
            .with(nobody, document, signer, now)?;
        Ok(())
    }

    /// An entry whose document has the DID `did` and the keys in `store`.
    fn publish(
        &mut self,
        did: String,
        store: &dyn KeyBackend,
        key_id: &str,
        keys: &DidWebvhChangeKeys<'_>,
        now: DateTime<Utc>,
    ) -> Result<(), DidWebvhWriteError> {
        let old = self.last();
        let members = old.document.as_object().into_iter().flat_map(Map::keys);
        for name in members {
            if !OWN_MEMBERS.contains(&name.as_str()) {
                return Err(DidWebvhWriteError::UnknownMember(name.clone()));
            }
        }
        // Every address it had, and not the one it has.
        let aliases = old.document.get("alsoKnownAs").and_then(Value::as_array);
        let mut aliases = aliases.cloned().unwrap_or_default();
        aliases.push(json!(old.did()));
        aliases.retain(|alias| *alias != did);

        let mut document = document(store, did, key_id)?;
        if !aliases.is_empty() {
            document["alsoKnownAs"] = Value::Array(aliases);
        }
        let parameters = Value::Object(keys.parameters(&document, &self.text)?);
        *self = self.with(parameters, document, keys.signer, now)?;
        Ok(())
    }

    /// This log with one more entry.
    fn with(
        &self,
        parameters: Value,
        document: Value,
        signer: &KeyEntry,
        now: DateTime<Utc>,
    ) -> Result<Self, DidWebvhWriteError> {
        let before = &self.last().version_id;
        let number = self.history.versions().len() + 1;
        let did = document["id"].as_str().unwrap_or_default().to_owned();
        let entry = content(before, now, parameters, document);
        append(self.text.clone(), number, before, entry, &did, signer, now)
    }

    fn last(&self) -> &DidWebvhVersion {
        let versions = self.history.versions();
        versions
            .last()
            .expect("a history that was read has a version")
    }
}

/// The document of `did`, with the keys `store` has under `key_id`.
fn document(
    store: &dyn KeyBackend,
    did: String,
    key_id: &str,
) -> Result<Value, DidWebvhWriteError> {
    document_of(store, did, key_id).map_err(|e| DidWebvhWriteError::DocumentKeys(e.to_string()))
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

/// `text` with `entry` hashed, signed and added to it, once a verifier would accept it.
fn append(
    mut text: String,
    number: usize,
    before: &str,
    mut entry: Map<String, Value>,
    did: &str,
    signer: &KeyEntry,
    now: DateTime<Utc>,
) -> Result<DidWebvhLog, DidWebvhWriteError> {
    let id = version_id(&entry, number, before);
    let id = id.map_err(|reason| DidWebvhError::Entry { number, reason })?;
    entry.insert("versionId".to_owned(), Value::String(id));
    let proof = proof::create(signer, &entry, &stated(now))?;
    entry.insert("proof".to_owned(), json!([proof]));
    text.push_str(&Value::Object(entry).to_string());
    text.push('\n');
    Ok(DidWebvhLog::open(did, &text, now)?)
}

/// `key` as a log writes it, if it may sign one.
pub(super) fn change_key(key: &PublicKey) -> Result<String, DidWebvhWriteError> {
    if key.algorithm() == KeyAlgorithm::Ed25519 {
        Ok(key.multikey())
    } else {
        Err(DidWebvhWriteError::NotEd25519)
    }
}
