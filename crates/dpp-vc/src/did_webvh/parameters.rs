//! The settings a log carries from entry to entry: who may sign the next one.

use std::rc::Rc;

use serde_json::{Map, Value};

use super::LogEntryError;
use super::witness::Witnesses;

/// The one version of the method that is read.
const METHOD: &str = "did:webvh:1.0";

/// The largest `ttl`, 2^31.
const MAX_TTL: u64 = 1 << 31;

/// The settings after an entry.
#[derive(Default)]
pub(super) struct Parameters {
    /// The keys that may sign changes, as Multikeys.
    pub update_keys: Vec<String>,
    /// If not empty, the hashes of the only keys the next entry may bring.
    pub next_key_hashes: Vec<String>,
    /// Whether the DID may move to another address.
    pub portable: bool,
    pub deactivated: bool,
    /// Who approves the entries after this one, if anybody.
    pub witnesses: Option<Rc<Witnesses>>,
}

fn refused(name: &str) -> LogEntryError {
    LogEntryError::Parameter(name.to_owned())
}

impl Parameters {
    /// The settings after an entry that gives `given`. `before` are those after the entry
    /// before it, `None` for the first.
    ///
    /// What an entry leaves out stays as it was. An unknown name is refused, as the method
    /// requires. `null` is read as the default, which it asks readers to do for logs made
    /// before its version 1.0.
    pub(super) fn after(
        before: Option<&Self>,
        given: &Map<String, Value>,
    ) -> Result<Self, LogEntryError> {
        let is_first = before.is_none();
        let witnesses = given.get("witness").map(Witnesses::parse).transpose()?;
        for (name, value) in given {
            let allowed = match name.as_str() {
                "method" => value == METHOD,
                "scid" => is_first && value.is_string(),
                "updateKeys" | "nextKeyHashes" | "watchers" => {
                    value.is_null() || strings(value).is_some()
                }
                "portable" => value.is_null() || value.is_boolean(),
                "deactivated" => value.is_null() || value.is_boolean(),
                "ttl" => value.is_null() || value.as_u64().is_some_and(|ttl| ttl <= MAX_TTL),
                "witness" => witnesses.is_some(),
                _ => false,
            };
            if !allowed {
                return Err(refused(name));
            }
        }
        // While keys are announced in advance, nothing about them may be left unsaid.
        let announced = before.is_some_and(|b| !b.next_key_hashes.is_empty());
        let required: &[&str] = match (is_first, announced) {
            (true, _) => &["method", "scid", "updateKeys"],
            (false, true) => &["updateKeys", "nextKeyHashes"],
            (false, false) => &[],
        };
        if let Some(missing) = required.iter().find(|name| !given.contains_key(**name)) {
            return Err(refused(missing));
        }

        let list = |name: &str, before: Option<&Vec<String>>| match given.get(name) {
            Some(value) => strings(value).unwrap_or_default(),
            None => before.cloned().unwrap_or_default(),
        };
        let flag = |name: &str, before: Option<bool>| match given.get(name) {
            Some(value) => value.as_bool().unwrap_or_default(),
            None => before.unwrap_or_default(),
        };
        let after = Self {
            update_keys: list("updateKeys", before.map(|b| &b.update_keys)),
            next_key_hashes: list("nextKeyHashes", before.map(|b| &b.next_key_hashes)),
            portable: flag("portable", before.map(|b| b.portable)),
            deactivated: flag("deactivated", before.map(|b| b.deactivated)),
            witnesses: witnesses.unwrap_or_else(|| before.and_then(|b| b.witnesses.clone())),
        };
        // Only the first entry can allow moving. A later one can end it.
        if !is_first && given.get("portable") == Some(&Value::Bool(true)) {
            return Err(refused("portable"));
        }
        Ok(after)
    }
}

/// A JSON array of strings.
fn strings(value: &Value) -> Option<Vec<String>> {
    let items = value.as_array()?.iter();
    items.map(|v| v.as_str().map(str::to_owned)).collect()
}
