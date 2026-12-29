//! Witnesses: others who approve each change, so that the maker alone cannot rewrite a log.
//!
//! Their approvals are proofs in a second file, `did-witness.json`. A proof signs the
//! `versionId` of one entry, and stands for every entry before it as well.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use dpp_crypto::jws::{KeyAlgorithm, PublicKey};
use serde_json::{Map, Value};

use super::proof::{self, EntryHash};
use super::{DidWebvhError, DidWebvhVersion, LogEntryError};

/// Who approves changes, and how many of them have to.
pub(super) struct Witnesses {
    threshold: usize,
    /// Their keys, as Multikeys. The DID of a witness is `did:key:` and its key.
    keys: BTreeSet<String>,
}

impl Witnesses {
    /// Read the `witness` parameter. `{}` stands for no witnesses.
    ///
    /// The method forbids reading a list with a mistake as no list, so one is refused: no
    /// threshold or one that cannot be met, a witness named twice, or one whose DID is not
    /// a `did:key` with a key of the kind that signs here.
    pub(super) fn parse(value: &Value) -> Result<Option<Rc<Self>>, LogEntryError> {
        if value.is_null() || value.as_object().is_some_and(Map::is_empty) {
            return Ok(None);
        }
        Self::stated(value)
            .map(|witnesses| Some(Rc::new(witnesses)))
            .ok_or_else(|| LogEntryError::Parameter("witness".to_owned()))
    }

    fn stated(value: &Value) -> Option<Self> {
        let threshold = usize::try_from(value.get("threshold")?.as_u64()?).ok()?;
        let named = value.get("witnesses")?.as_array()?;
        let keys = named.iter().map(|witness| {
            let multikey = witness.get("id")?.as_str()?.strip_prefix("did:key:")?;
            let key = PublicKey::from_multikey(multikey)?;
            (key.algorithm() == KeyAlgorithm::Ed25519).then(|| multikey.to_owned())
        });
        let keys = keys.collect::<Option<BTreeSet<_>>>()?;
        let is_sound = keys.len() == named.len() && (1..=keys.len()).contains(&threshold);
        is_sound.then_some(Self { threshold, keys })
    }
}

/// What one list of witnesses has to approve: the entries `first` to `last`, counted from 1.
struct Duty {
    witnesses: Rc<Witnesses>,
    first: usize,
    last: usize,
}

/// Who has to approve which entries of a log.
#[derive(Default)]
pub(super) struct Duties(Vec<Duty>);

impl Duties {
    /// Entry `number` needs the approval of `witnesses`. Entries are added in order.
    pub(super) fn add(&mut self, witnesses: &Rc<Witnesses>, number: usize) {
        match self.0.last_mut() {
            Some(duty) if Rc::ptr_eq(&duty.witnesses, witnesses) => duty.last = number,
            _ => self.0.push(Duty {
                witnesses: Rc::clone(witnesses),
                first: number,
                last: number,
            }),
        }
    }

    /// Check that each entry was approved by enough of its witnesses.
    ///
    /// `file` is the content of `did-witness.json`, if there is one. A proof in it that
    /// does not count, for whatever reason, is passed over: the method lets a file hold
    /// proofs for entries that are not published yet.
    pub(super) fn check(
        &self,
        versions: &[DidWebvhVersion],
        file: Option<&str>,
    ) -> Result<(), DidWebvhError> {
        let Some(first) = self.0.first() else {
            return Ok(());
        };
        let refused = |number, reason| Err(DidWebvhError::Entry { number, reason });
        let Some(file) = file else {
            return refused(first.first, LogEntryError::Witnesses);
        };
        let keys = self.0.iter().flat_map(|duty| &duty.witnesses.keys);
        let keys: BTreeSet<String> = keys.cloned().collect();
        let approved = approvals(file, versions, &keys)?;
        for duty in &self.0 {
            let witnesses = &duty.witnesses;
            let up_to = |key: &String| approved.get(key.as_str()).copied().unwrap_or(0);
            let mut up_to: Vec<usize> = witnesses.keys.iter().map(up_to).collect();
            up_to.sort_unstable_by(|a, b| b.cmp(a));
            // As many witnesses as it takes approved the entries up to this one.
            let enough = up_to.get(witnesses.threshold - 1).copied().unwrap_or(0);
            if enough < duty.last {
                return refused(duty.first.max(enough + 1), LogEntryError::Unwitnessed);
            }
        }
        Ok(())
    }
}

/// The last entry each of `keys` approved, by its number.
///
/// Each proof is verified once and its key looked up, so the work grows with the file and
/// not with the log times the file. One for a version that is not in this log is evidence of nothing in it: a
/// witness of two DIDs signs for both with the same key.
fn approvals<'a>(
    file: &str,
    versions: &[DidWebvhVersion],
    keys: &'a BTreeSet<String>,
) -> Result<BTreeMap<&'a str, usize>, DidWebvhError> {
    let Ok(Value::Array(items)) = serde_json::from_str(file) else {
        return Err(DidWebvhError::WitnessFile);
    };
    let numbers: BTreeMap<&str, usize> = versions
        .iter()
        .zip(1..)
        .map(|(version, number)| (version.version_id.as_str(), number))
        .collect();
    let mut approved = BTreeMap::new();
    for item in &items {
        let id = item.get("versionId").and_then(Value::as_str);
        let number = id.and_then(|id| numbers.get(id));
        let proofs = item.get("proof").and_then(Value::as_array);
        let (Some(id), Some(number), Some(proofs)) = (id, number, proofs) else {
            continue;
        };
        let signed = Map::from_iter([("versionId".to_owned(), Value::from(id))]);
        let Some(signed) = EntryHash::of(&signed) else {
            continue;
        };
        for key in proofs
            .iter()
            .filter_map(|proof| proof::check(proof, &signed, keys).ok())
        {
            let last = approved.entry(key).or_insert(0);
            *last = (*last).max(*number);
        }
    }
    Ok(approved)
}
