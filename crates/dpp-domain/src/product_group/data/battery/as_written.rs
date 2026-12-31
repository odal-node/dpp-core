//! [`AsWritten`] — a code, and the word an earlier schema version had for it.

use serde::de::{DeserializeOwned, IntoDeserializer};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The codes that schema versions before v3.0.0 had another word for.
pub trait EarlierWords: Copy + Eq + 'static {
    /// Each such code with its earlier word.
    const EARLIER_WORDS: &'static [(Self, &'static str)];
}

/// A code of a closed list, in the word it was written with.
///
/// Schema v3.0.0 states these by the European Commission's codes, `reused` for example, where the
/// versions before it had `re-used`. Both are read. A signature covers the word itself, so a
/// passport that has the earlier one is written back with it. A new passport takes the code:
/// `BatteryStatus::ReUsed.into()`. A change to a passport that declares an earlier version takes the
/// word of that version: [`AsWritten::earlier`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsWritten<C> {
    value: C,
    earlier_word: Option<&'static str>,
}

impl<C: Copy> AsWritten<C> {
    /// What the word says, whichever of the two it is.
    #[must_use]
    pub const fn value(&self) -> C {
        self.value
    }
}

impl<C: EarlierWords> AsWritten<C> {
    /// `value` as the schema versions before v3.0.0 wrote it: in the earlier word, or by the code
    /// where they had the same one.
    ///
    /// A passport is held to the version it declares, so a status that changes on a v2.12.0
    /// passport is stated this way: `AsWritten::earlier(BatteryStatus::ReUsed)`.
    #[must_use]
    pub fn earlier(value: C) -> Self {
        let earlier = C::EARLIER_WORDS.iter().find(|(code, _)| *code == value);
        Self {
            value,
            earlier_word: earlier.map(|(_, word)| *word),
        }
    }
}

impl<C> From<C> for AsWritten<C> {
    fn from(value: C) -> Self {
        Self {
            value,
            earlier_word: None,
        }
    }
}

impl<C: Serialize> Serialize for AsWritten<C> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.earlier_word {
            Some(word) => serializer.serialize_str(word),
            None => self.value.serialize(serializer),
        }
    }
}

impl<'de, C: EarlierWords + DeserializeOwned> Deserialize<'de> for AsWritten<C> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let written = String::deserialize(deserializer)?;
        let earlier = C::EARLIER_WORDS.iter().find(|(_, word)| *word == written);
        match earlier {
            Some((value, word)) => Ok(Self {
                value: *value,
                earlier_word: Some(word),
            }),
            None => C::deserialize(written.into_deserializer()).map(Self::from),
        }
    }
}
