//! [`BatteryChemistries`] — what a battery states as its chemistry.

use dpp_rules::batteries::chemistry::LISTED_CHEMISTRIES;
use serde::{Deserialize, Serialize};

use super::chemistry::BatteryChemistry;
use super::error::BatteryChemistriesError;

/// The chemistries a battery states, each once: one, or several for a pack that mixes cells.
///
/// From schema v3.0.0 on, a passport states a list of codes. Before it, a passport stated one text
/// with a word of its own for a listed chemistry, such as `LFP`. A passport that is signed cannot
/// be rewritten, so what was read as a text is written back as that same text, letter for letter,
/// and [`as_slice`](Self::as_slice) says which chemistry it names in either form.
///
/// The two forms are not equal, because they are different content under a signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct BatteryChemistries {
    chemistries: Vec<BatteryChemistry>,
    /// The text of a passport from before v3.0.0, and `None` for a list.
    text: Option<String>,
}

/// The two forms on the wire.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Written {
    Text(String),
    List(Vec<BatteryChemistry>),
}

impl BatteryChemistries {
    /// Build the list, refusing an empty one, a blank entry and a chemistry stated twice.
    ///
    /// A code given as [`Other`](BatteryChemistry::Other) becomes the chemistry it names, as it does
    /// when the list is read back.
    ///
    /// # Errors
    ///
    /// [`BatteryChemistriesError`], naming the position of the first entry at fault.
    pub fn new(chemistries: Vec<BatteryChemistry>) -> Result<Self, BatteryChemistriesError> {
        if chemistries.is_empty() {
            return Err(BatteryChemistriesError::Empty);
        }
        let chemistries: Vec<BatteryChemistry> = chemistries
            .into_iter()
            .map(|chemistry| BatteryChemistry::from(String::from(chemistry)))
            .collect();
        for (at, chemistry) in chemistries.iter().enumerate() {
            if chemistry.code().trim().is_empty() {
                return Err(BatteryChemistriesError::Blank { at });
            }
            if chemistries[..at].contains(chemistry) {
                return Err(BatteryChemistriesError::Repeated { at });
            }
        }
        Ok(Self {
            chemistries,
            text: None,
        })
    }

    /// The one text of a passport from before v3.0.0. A new passport uses [`new`](Self::new).
    ///
    /// An earlier word is matched exactly, as those versions did, and any other text names no
    /// listed chemistry.
    #[must_use]
    pub fn from_earlier_text(text: impl Into<String>) -> Self {
        let text = text.into();
        let listed = LISTED_CHEMISTRIES
            .iter()
            .find(|listed| listed.earlier_word == Some(text.as_str()));
        let chemistry = match listed {
            Some(listed) => BatteryChemistry::from(listed.code.to_owned()),
            None => BatteryChemistry::Other(text.clone()),
        };
        Self {
            chemistries: vec![chemistry],
            text: Some(text),
        }
    }

    /// The chemistries, in the order they were given.
    #[must_use]
    pub fn as_slice(&self) -> &[BatteryChemistry] {
        &self.chemistries
    }

    /// The text this was stated as, where it comes from a passport from before v3.0.0.
    #[must_use]
    pub fn earlier_text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// Each chemistry as it is written in the passport: a code, or the text as declared.
    #[must_use]
    pub fn as_written(&self) -> Vec<&str> {
        match &self.text {
            Some(text) => vec![text],
            None => self
                .chemistries
                .iter()
                .map(BatteryChemistry::code)
                .collect(),
        }
    }
}

impl TryFrom<Written> for BatteryChemistries {
    type Error = BatteryChemistriesError;

    fn try_from(written: Written) -> Result<Self, Self::Error> {
        match written {
            Written::Text(text) => Ok(Self::from_earlier_text(text)),
            Written::List(chemistries) => Self::new(chemistries),
        }
    }
}

impl From<BatteryChemistries> for Written {
    fn from(stated: BatteryChemistries) -> Self {
        match stated.text {
            Some(text) => Self::Text(text),
            None => Self::List(stated.chemistries),
        }
    }
}
