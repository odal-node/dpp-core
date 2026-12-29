//! Checking a whole log, and asking it for a key.

use std::collections::BTreeSet;

use chrono::{DateTime, Duration, Utc};
use dpp_crypto::jws::{PublicKey, extract_kid_from_jws, resolve_verification_key};
use serde_json::Value;

use super::entry::{Entry, key_hash, version_id};
use super::identifier::scid;
use super::parameters::Parameters;
use super::proof::{self, EntryHash};
use super::witness::Duties;
use super::{DidWebvhError, DidWebvhVersion, LogEntryError};

/// How far ahead of the reader's clock an entry's time may be. The method recommends no
/// more than five minutes.
const CLOCK_TOLERANCE: Duration = Duration::minutes(5);

/// The checked history of a `did:webvh` DID.
///
/// The only way to one is [`Self::read`], so whoever holds it knows that every entry
/// checked out. What that proves, and what it does not, is in the
/// [module documentation](super).
#[derive(Debug, Clone, PartialEq)]
pub struct DidWebvhHistory {
    versions: Vec<DidWebvhVersion>,
    /// The hash of every key that signed a change, for as long as each signed only one.
    spent: BTreeSet<String>,
    /// The hash of every key that was announced for a change, for as long as that was so.
    announced: BTreeSet<String>,
    /// Whether every key was announced, changed the log once, and was never announced again.
    has_single_use_keys: bool,
    deactivated: bool,
    finished: bool,
}

impl DidWebvhHistory {
    /// Check `log`, the content of a `did.jsonl` file, as the history of `did`.
    ///
    /// Every entry is checked, in order: its place and its hash, its time, its settings,
    /// that a key signed it that was allowed to, and that its document belongs to the same
    /// code. One bad entry refuses the whole log, also when the entries before it are good.
    ///
    /// `did` has to be the DID of one of the entries. A DID that moved is found under its
    /// old address as well as under the new one.
    ///
    /// `now` is a parameter and not a call to the clock, so a caller decides whose time
    /// counts. Bound the size of `log` before you call this: the work grows with it, at
    /// about the same rate whatever the log is made of.
    ///
    /// # Errors
    ///
    /// [`DidWebvhError`], which names the entry and the rule it breaks. A log whose changes
    /// witnesses approve is refused with [`LogEntryError::Witnesses`] when nothing else is
    /// wrong with it. Then get the file with their proofs, and call [`Self::read_witnessed`].
    pub fn read(did: &str, log: &str, now: DateTime<Utc>) -> Result<Self, DidWebvhError> {
        Self::checked(did, log, None, now)
    }

    /// Check `log` as [`Self::read`] does, and that its witnesses approved it.
    ///
    /// `witness_file` is the content of `did-witness.json`, which is at
    /// [`did_webvh_witness_url`](super::did_webvh_witness_url). Every entry that has
    /// witnesses needs the proofs of as many as the log asks for, each for that entry or for
    /// a later one. A log without witnesses is read as if there were no file. Bound the size of
    /// the file as you do that of the log.
    ///
    /// The maker names the witnesses, and can name keys of their own. So this says that the
    /// log keeps its own rule, and not that anybody independent watched it.
    ///
    /// # Errors
    ///
    /// Those of [`Self::read`], [`DidWebvhError::WitnessFile`], and
    /// [`LogEntryError::Unwitnessed`] for the first entry that too few approved.
    pub fn read_witnessed(
        did: &str,
        log: &str,
        witness_file: &str,
        now: DateTime<Utc>,
    ) -> Result<Self, DidWebvhError> {
        Self::checked(did, log, Some(witness_file), now)
    }

    fn checked(
        did: &str,
        log: &str,
        witness_file: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<Self, DidWebvhError> {
        let scid = scid(did)?;
        let log = log.strip_suffix('\n').unwrap_or(log);
        if log.is_empty() {
            return Err(DidWebvhError::EmptyLog);
        }
        let mut versions: Vec<DidWebvhVersion> = Vec::new();
        let mut settings: Option<Parameters> = None;
        let mut duties = Duties::default();
        let mut spent = BTreeSet::new();
        let mut announced = BTreeSet::new();
        let mut has_single_use_keys = true;
        for (index, line) in log.split('\n').enumerate() {
            let number = index + 1;
            let refused = |reason| DidWebvhError::Entry { number, reason };
            let entry = Entry::parse(line).map_err(refused)?;
            let before = settings.as_ref().zip(versions.last());
            let after = check(&entry, number, scid, before, now).map_err(refused)?;
            let was_announced = settings
                .as_ref()
                .is_none_or(|s| !s.next_key_hashes.is_empty());
            // A list of witnesses counts from the entry after the one that brings it, and at
            // once where there was none.
            let witnesses = settings.as_ref().and_then(|s| s.witnesses.as_ref());
            if let Some(witnesses) = witnesses.or(after.witnesses.as_ref()) {
                duties.add(witnesses, number);
            }
            // What breaks this rule once cannot be changed here, so nothing more is collected.
            if has_single_use_keys {
                let is_new = match after.update_keys.single() {
                    Some(key) => was_announced && spent.insert(key_hash(key)),
                    None => after.update_keys.is_empty() && after.next_key_hashes.is_empty(),
                };
                let mut next = after.next_key_hashes.iter();
                has_single_use_keys = is_new && !next.any(|hash| spent.contains(hash));
                announced.extend(after.next_key_hashes.iter().cloned());
            }
            settings = Some(after);
            versions.push(DidWebvhVersion {
                version_id: entry.version_id,
                version_time: entry.version_time,
                document: entry.document,
            });
        }
        if !versions.iter().any(|version| version.did() == did) {
            return Err(DidWebvhError::OtherDid);
        }
        duties.check(&versions, witness_file)?;
        let settings = settings.unwrap_or_default();
        let is_open = !settings.next_key_hashes.is_empty();
        let finished = settings.update_keys.is_empty() && !is_open;
        Ok(Self {
            versions,
            spent,
            announced,
            deactivated: settings.deactivated,
            finished,
            has_single_use_keys: has_single_use_keys && (is_open || finished),
        })
    }

    /// Every version, the oldest first. There is at least one.
    #[must_use]
    pub fn versions(&self) -> &[DidWebvhVersion] {
        &self.versions
    }

    /// Whether every change was made as this library makes it: by one key that the entry
    /// before announced, that made no other, and that is not announced again. The last two
    /// entries of a finished log share one.
    pub(super) fn has_single_use_keys(&self) -> bool {
        self.has_single_use_keys
    }

    /// Whether `key` was ever used for a change, in a log with
    /// [single-use keys](Self::has_single_use_keys).
    pub(super) fn has_spent(&self, key: &PublicKey) -> bool {
        self.spent.contains(&key_hash(&key.multikey()))
    }

    /// Whether `key` was ever used for a change or announced for one, in such a log.
    pub(super) fn has_change_key(&self, key: &PublicKey) -> bool {
        self.has_spent(key) || self.announced.contains(&key_hash(&key.multikey()))
    }

    /// Whether the last entry deactivated the DID.
    #[must_use]
    pub fn is_deactivated(&self) -> bool {
        self.deactivated
    }

    /// Whether nothing can follow the last entry, because no key may sign one.
    ///
    /// Then this copy cannot be one whose end was cut off, as any other may be. It does not
    /// say that there is no second log: whoever stole an announced change key can write
    /// another entry after an earlier one, and finish that.
    #[must_use]
    pub fn is_finished(&self) -> bool {
        self.finished || self.deactivated
    }

    /// The version that counts: the last one, or `None` when the DID is deactivated.
    #[must_use]
    pub fn current(&self) -> Option<&DidWebvhVersion> {
        self.versions.last().filter(|_| !self.deactivated)
    }

    /// The public key a JWS names, if the current version still lists it.
    ///
    /// This is [`resolve_verification_key`] over the current document, and one thing more: a
    /// token signed before the DID moved names the key under the old address, and the current
    /// document lists it under the new one. The code in both is the same, so they are one
    /// DID, and the key is looked up under the name the token uses. Only an address this
    /// history has had counts, and only a key the current document lists under its own address.
    ///
    /// **Do not show a reader the address in the token.** An earlier address is only what
    /// the history claims, and anybody can start one with somebody else's address. The
    /// address to show is the one the log was fetched from.
    ///
    /// `None` for a key the maker has withdrawn, whenever the token was signed. When it was
    /// signed is not in the token, so an old signature cannot be told here from one a thief
    /// makes today with an old key.
    #[must_use]
    pub fn resolve_verification_key(&self, jws: &str) -> Option<PublicKey> {
        let current = self.current()?;
        let kid = extract_kid_from_jws(jws)?;
        let (named, _) = kid.split_once('#')?;
        if !self.versions.iter().any(|version| version.did() == named) {
            return None;
        }
        let document = exchanged(&current.document, current.did(), named);
        resolve_verification_key(&document, jws)
    }
}

/// `value` with the DIDs `a` and `b` in each other's place, alone or before a `#`.
///
/// Both ways, so that what was different stays different. A document can still have a key
/// under the old address, for another use, and writing only the new address as the old one
/// would make the two one key.
fn exchanged(value: &Value, a: &str, b: &str) -> Value {
    let is_end = |rest: &&str| rest.is_empty() || rest.starts_with('#');
    match value {
        Value::String(text) => {
            let after = |did| text.strip_prefix(did).filter(is_end);
            match (after(a), after(b)) {
                (Some(rest), _) => Value::String(format!("{b}{rest}")),
                (_, Some(rest)) => Value::String(format!("{a}{rest}")),
                _ => value.clone(),
            }
        }
        Value::Array(items) => items.iter().map(|v| exchanged(v, a, b)).collect(),
        Value::Object(members) => members
            .iter()
            .map(|(name, v)| (name.clone(), exchanged(v, a, b)))
            .collect(),
        _ => value.clone(),
    }
}

/// Check one entry against the one before it, and return the settings after it.
fn check(
    entry: &Entry,
    number: usize,
    scid: &str,
    before: Option<(&Parameters, &DidWebvhVersion)>,
    now: DateTime<Utc>,
) -> Result<Parameters, LogEntryError> {
    if before.is_some_and(|(settings, _)| settings.deactivated) {
        return Err(LogEntryError::AfterDeactivation);
    }
    let settings = Parameters::after(before.map(|(settings, _)| settings), &entry.parameters)?;
    if before.is_none() {
        let claimed = entry.parameters.get("scid").and_then(Value::as_str);
        if claimed != Some(scid) || entry.expected_scid(scid).as_deref() != Some(scid) {
            return Err(LogEntryError::Scid);
        }
    }
    let version_before = before.map_or(scid, |(_, version)| &version.version_id);
    if entry.version_id != version_id(&entry.unsigned, number, version_before)? {
        return Err(LogEntryError::VersionId);
    }
    let is_later = before.is_none_or(|(_, version)| entry.version_time > version.version_time);
    if !is_later || entry.version_time > now + CLOCK_TOLERANCE {
        return Err(LogEntryError::VersionTime);
    }

    check_document_id(entry, scid, &settings, before.map(|(_, version)| version))?;

    let announced = before.filter(|(settings, _)| !settings.next_key_hashes.is_empty());
    if let Some((settings_before, _)) = announced {
        let hashes: BTreeSet<&String> = settings_before.next_key_hashes.iter().collect();
        let is_announced = |key: &String| hashes.contains(&key_hash(key));
        if !settings.update_keys.iter().all(is_announced) {
            return Err(LogEntryError::UnannouncedKey);
        }
    }
    // The first entry, and one that brings announced keys, is signed by its own keys. Any
    // other is signed by a key of the entry before.
    let authorized = match (before, announced) {
        (Some((settings_before, _)), None) => &settings_before.update_keys,
        _ => &settings.update_keys,
    };
    if entry.proofs.is_empty() {
        return Err(LogEntryError::Proof);
    }
    let hash = EntryHash::of(&entry.unsigned).ok_or(LogEntryError::Proof)?;
    for proof in &entry.proofs {
        proof::check(proof, &hash, authorized.as_set())?;
    }
    Ok(settings)
}

/// The document's `id` carries the code of the log, and the address of the entry before
/// unless this entry moves the DID in the way the method allows.
fn check_document_id(
    entry: &Entry,
    expected_scid: &str,
    settings: &Parameters,
    before: Option<&DidWebvhVersion>,
) -> Result<(), LogEntryError> {
    let id = entry.document.get("id").and_then(Value::as_str);
    let id = id.ok_or(LogEntryError::DocumentId)?;
    if scid(id) != Ok(expected_scid) {
        return Err(LogEntryError::DocumentId);
    }
    let Some(old) = before.map(DidWebvhVersion::did).filter(|old| *old != id) else {
        return Ok(());
    };
    let aliases = entry.document.get("alsoKnownAs").and_then(Value::as_array);
    if settings.portable && aliases.is_some_and(|a| a.iter().any(|alias| alias == old)) {
        Ok(())
    } else {
        Err(LogEntryError::Move)
    }
}
