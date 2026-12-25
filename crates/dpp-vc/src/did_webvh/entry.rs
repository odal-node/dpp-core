//! One line of a log, and the hashes that tie it to the others.

use chrono::{DateTime, Utc};
use dpp_crypto::jws::canonicalize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use super::LogEntryError;

/// The text that stands for the code while the code itself is being computed.
pub(super) const SCID_PLACEHOLDER: &str = "{SCID}";

/// The head of a multihash: SHA-256, 32 bytes.
const SHA2_256: [u8; 2] = [0x12, 0x20];

/// A log entry whose members are all there. Nothing about them is checked yet.
pub(super) struct Entry {
    pub version_id: String,
    pub version_time: DateTime<Utc>,
    pub parameters: Map<String, Value>,
    pub document: Value,
    pub proofs: Vec<Value>,
    /// The whole entry without its proofs: what is hashed and signed.
    pub unsigned: Map<String, Value>,
}

impl Entry {
    pub(super) fn parse(line: &str) -> Result<Self, LogEntryError> {
        let Ok(Value::Object(mut unsigned)) = serde_json::from_str(line) else {
            return Err(LogEntryError::NotAnEntry);
        };
        let Some(Value::Array(proofs)) = unsigned.remove("proof") else {
            return Err(LogEntryError::NotAnEntry);
        };
        let member = |name: &str| unsigned.get(name).ok_or(LogEntryError::NotAnEntry);
        let text = |name: &str| member(name)?.as_str().ok_or(LogEntryError::NotAnEntry);
        let object = |name: &str| member(name)?.as_object().ok_or(LogEntryError::NotAnEntry);
        let entry = Self {
            version_id: text("versionId")?.to_owned(),
            version_time: utc(text("versionTime")?).ok_or(LogEntryError::VersionTime)?,
            parameters: object("parameters")?.clone(),
            document: Value::Object(object("state")?.clone()),
            proofs,
            unsigned: unsigned.clone(),
        };
        if unsigned.len() == 4 {
            Ok(entry)
        } else {
            Err(LogEntryError::NotAnEntry)
        }
    }

    /// The code a DID has whose first entry is this one, given the code it claims.
    pub(super) fn expected_scid(&self, claimed: &str) -> Option<String> {
        let mut entry = self.unsigned.clone();
        entry.insert(
            "versionId".to_owned(),
            Value::String(SCID_PLACEHOLDER.to_owned()),
        );
        // The method has the code replaced in the entry's text, wherever it stands.
        let text = Value::Object(entry).to_string();
        let text = text.replace(claimed, SCID_PLACEHOLDER);
        hash_of(&serde_json::from_str(&text).ok()?)
    }
}

/// The `versionId` an entry with the content of `unsigned` has as number `number`, after an
/// entry whose `versionId` is `before`. For the first entry, `before` is the code.
pub(super) fn version_id(
    unsigned: &Map<String, Value>,
    number: usize,
    before: &str,
) -> Result<String, LogEntryError> {
    let mut entry = unsigned.clone();
    entry.insert("versionId".to_owned(), Value::String(before.to_owned()));
    let hash = hash_of(&Value::Object(entry)).ok_or(LogEntryError::NotAnEntry)?;
    Ok(format!("{number}-{hash}"))
}

/// The code of a first entry that has [`SCID_PLACEHOLDER`] wherever the code goes, and the
/// entry with the code in those places.
pub(super) fn with_scid(entry: &Map<String, Value>) -> Option<(String, Map<String, Value>)> {
    let entry = Value::Object(entry.clone());
    let scid = hash_of(&entry)?;
    let text = entry.to_string().replace(SCID_PLACEHOLDER, &scid);
    Some((scid, serde_json::from_str(&text).ok()?))
}

/// The hash of a key as `nextKeyHashes` announces it.
pub(super) fn key_hash(multikey: &str) -> String {
    multihash(multikey.as_bytes())
}

/// The hash of a JSON value in its canonical form.
fn hash_of(value: &Value) -> Option<String> {
    canonicalize(value).ok().map(|bytes| multihash(&bytes))
}

/// The base58btc of a SHA-256 multihash, the only hash the method allows. A hash is
/// compared as this text, so one of another kind matches nothing.
fn multihash(bytes: &[u8]) -> String {
    let hash = [&SHA2_256[..], &Sha256::digest(bytes)].concat();
    bs58::encode(hash).into_string()
}

/// A time that says it is UTC, by `Z` or `+00:00`.
fn utc(text: &str) -> Option<DateTime<Utc>> {
    let has_t = text.as_bytes().get(10) == Some(&b'T');
    let is_utc = text.ends_with('Z') || text.ends_with("+00:00");
    let time = DateTime::parse_from_rfc3339(text).ok()?;
    (has_t && is_utc).then(|| time.to_utc())
}
