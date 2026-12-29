//! [`LeftOut`] — what a stored passport held that this build did not read.

use serde_json::Value;

use super::record::{PASSPORT_WIRE_KEYS, Passport};
use crate::error::dpp::DppError;

/// The keys and values of a stored passport that this build did not read, each
/// as a JSON pointer into the document.
///
/// # Why a read has to remember this
///
/// [`Passport`] ignores a key it does not know, so that a document written by a
/// newer build stays readable. A build that then changes the passport and saves
/// it writes back only what it read, and the ignored keys are gone from the
/// store with no error. That happens after a rollback, during a rolling upgrade,
/// or when two releases share one store.
///
/// Reading may therefore ignore what it does not know, and saving may not.
/// [`Passport::from_stored`] records here what it left out, the record travels
/// with the passport, and [`Passport::check_nothing_left_out`] refuses to save
/// one that lost something.
///
/// # What counts
///
/// The document is compared with what this build would write back, so a key
/// counts at any depth and whatever schema version the document names:
///
/// - a key that is not written back;
/// - a value read as a catch-all. A system boundary this build does not know is
///   read as `Other`, and saving it would replace the declared boundary.
///
/// What does not count, because nothing is lost:
///
/// - `null`, and an empty text, list or map in an envelope field that this build
///   knows and does not write when it is empty. An empty value under a key it
///   does not know counts, and so does an empty list in the product group data:
///   it can declare that there is none;
/// - what a lens renamed or restructured. A document read through a lens is
///   compared after it;
/// - the same value in another spelling, such as `1.0` and `1`.
///
/// A newer schema version is no reason on its own. A passport read in full can
/// be saved.
///
/// The type cannot be filled from outside this crate, only emptied. Emptying it
/// is the way to say that the loss is intended.
///
/// # How much it names
///
/// It names the first 100 places, or fewer once their pointers hold 64 KiB of text. One
/// long name above many unknown keys would otherwise be repeated for each of them. A
/// document that lost anything always has at least one place here, so
/// [`Self::is_empty`] and the refusal to save do not depend on the limit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LeftOut(Vec<String>);

/// How many places a [`LeftOut`] names.
const MAX_PLACES: usize = 100;

/// How many bytes of pointers a [`LeftOut`] holds before it names no further place.
const MAX_TEXT: usize = 64 << 10;

impl LeftOut {
    /// Whether the document was read in full.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A JSON pointer to each key or value that was left out, sorted. See [`Self`] for how
    /// many it names.
    #[must_use]
    pub fn pointers(&self) -> &[String] {
        &self.0
    }

    /// Compare the document `passport` was read from with what it writes back.
    fn between(stored: &Value, passport: &Passport) -> Result<Self, serde_json::Error> {
        let written = serde_json::to_value(passport)?;
        let mut noted = Noted::default();
        compare(stored, &written, &mut String::new(), &mut noted);
        noted.pointers.sort_unstable();
        Ok(Self(noted.pointers))
    }
}

impl Passport {
    /// Refuse to save this passport if it was read from a document that holds
    /// more than this build reads.
    ///
    /// For whoever writes a whole passport: a store's `create` and `update`, or a
    /// back-up provider. The default
    /// [`patch_fields`](crate::ports::passport_repo::PassportRepository::patch_fields)
    /// already asks, and so does [`transition_to`](Self::transition_to) when it
    /// publishes. A write that touches only named keys and leaves the rest of the
    /// stored document as it is loses nothing and need not.
    ///
    /// # Errors
    ///
    /// [`DppError::LeftOut`], naming what would be dropped, as far as [`LeftOut`] does.
    pub fn check_nothing_left_out(&self) -> Result<(), DppError> {
        if self.left_out.is_empty() {
            return Ok(());
        }
        Err(DppError::LeftOut {
            pointers: self.left_out.pointers().to_vec(),
        })
    }

    /// This passport, with what `stored` held beyond it recorded.
    pub(super) fn noting_what_was_left_out(mut self, stored: &Value) -> Result<Self, DppError> {
        self.left_out = LeftOut::between(stored, &self)
            .map_err(|error| DppError::Serialisation(error.to_string()))?;
        Ok(self)
    }
}

/// The places [`compare`] has found so far.
#[derive(Default)]
struct Noted {
    pointers: Vec<String>,
    text: usize,
}

impl Noted {
    fn is_full(&self) -> bool {
        self.pointers.len() >= MAX_PLACES || self.text >= MAX_TEXT
    }

    fn note(&mut self, at: &str) {
        if !self.is_full() {
            self.text += at.len();
            self.pointers.push(at.to_owned());
        }
    }
}

/// Record the pointer to what `stored` holds and `written` does not, until `noted` is full.
/// `at` is the pointer to both of them.
fn compare(stored: &Value, written: &Value, at: &mut String, noted: &mut Noted) {
    if noted.is_full() {
        return;
    }
    match (stored, written) {
        (Value::Object(stored), Value::Object(written)) => {
            for (key, value) in stored {
                let end = at.len();
                at.push('/');
                at.push_str(&key.replace('~', "~0").replace('/', "~1"));
                match written.get(key) {
                    Some(kept) => compare(value, kept, at, noted),
                    None if holds_nothing(value, at) => {}
                    None => noted.note(at),
                }
                at.truncate(end);
            }
        }
        (Value::Array(stored), Value::Array(written)) => {
            for (index, value) in stored.iter().enumerate() {
                let end = at.len();
                let kept = written.get(index).map(|kept| moved(value, kept, at));
                at.push('/');
                at.push_str(&index.to_string());
                match kept {
                    Some(kept) => compare(value, kept, at, noted),
                    None => noted.note(at),
                }
                at.truncate(end);
            }
        }
        // Every catch-all variant in this crate is called `Other`.
        (Value::String(stored), Value::String(written)) => {
            if stored != written && written.eq_ignore_ascii_case("other") {
                noted.note(at);
            }
        }
        (Value::Object(_) | Value::Array(_), _) => noted.note(at),
        _ => {}
    }
}

/// The envelope fields below the top level that are not written when they are
/// empty, each as its pointer without the first `/` and without list positions.
pub(super) const NESTED_OMITTED_WHEN_EMPTY: &[&str] = &[
    "complianceResult/violations",
    "complianceResult/violations/field",
    "complianceResult/warnings",
    "complianceResult/warnings/field",
    "lintResult/findings",
    "repairabilityScore/criteria",
];

/// Whether leaving out `value`, which stood at the pointer `at`, loses nothing.
fn holds_nothing(value: &Value, at: &str) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty() && omitted_when_empty(at),
        Value::Array(items) => items.is_empty() && omitted_when_empty(at),
        Value::Object(members) => members.is_empty() && omitted_when_empty(at),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Whether `at` is an envelope field this build knows and does not write when it
/// is empty. An empty value anywhere else says something: an unknown key, or a
/// list in the product group data that declares there is none.
fn omitted_when_empty(at: &str) -> bool {
    let field = at.strip_prefix('/').unwrap_or(at);
    if !field.contains('/') {
        return PASSPORT_WIRE_KEYS.contains(&field);
    }
    NESTED_OMITTED_WHEN_EMPTY.iter().any(|known| {
        let names = field
            .split('/')
            .filter(|step| step.parse::<usize>().is_err());
        known.split('/').eq(names)
    })
}

/// Where `written` holds what `stored` held. A component used to be stored as
/// the bare reference, and is written back with the reference inside it.
fn moved<'a>(stored: &Value, written: &'a Value, list: &str) -> &'a Value {
    if list == "/componentRefs" && stored.get("reference").is_none() {
        written.get("reference").unwrap_or(written)
    } else {
        written
    }
}
