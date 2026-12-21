//! [`ItemOutcome`] — what came of one item of a submission.

use serde::{Deserialize, Serialize};

/// What the registry says came of one item of a submission.
///
/// 🚨 [`Compliant`](Self::Compliant) is **not** *registered*. It says the item
/// passed validation, and where another item of the submission did not, nothing
/// in it is registered. Whether the submission succeeded is the task's answer,
/// [`RegistryTask::succeeded`](crate::RegistryTask::succeeded).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[non_exhaustive]
pub enum ItemOutcome {
    /// The item passed validation.
    Compliant,
    /// The item did not pass validation.
    NonCompliant,
    /// A correction created a new registration version for the item.
    Versioned,
    /// A correction would have changed nothing.
    NoEffectiveChange,
    /// A code outside the four above, exactly as the registry sent it.
    Unrecognised(String),
}

impl ItemOutcome {
    /// The wire value, spelled out so a renamed variant cannot change it.
    #[must_use]
    pub fn wire_str(&self) -> &str {
        match self {
            Self::Compliant => "ITEM_COMPLIANT",
            Self::NonCompliant => "ITEM_NON_COMPLIANT",
            Self::Versioned => "ITEM_VERSIONED",
            Self::NoEffectiveChange => "NO_EFFECTIVE_CHANGE",
            Self::Unrecognised(value) => value,
        }
    }
}

impl From<String> for ItemOutcome {
    fn from(value: String) -> Self {
        match value.as_str() {
            "ITEM_COMPLIANT" => Self::Compliant,
            "ITEM_NON_COMPLIANT" => Self::NonCompliant,
            "ITEM_VERSIONED" => Self::Versioned,
            "NO_EFFECTIVE_CHANGE" => Self::NoEffectiveChange,
            _ => Self::Unrecognised(value),
        }
    }
}

impl From<ItemOutcome> for String {
    fn from(outcome: ItemOutcome) -> Self {
        match outcome {
            ItemOutcome::Unrecognised(value) => value,
            known => known.wire_str().to_owned(),
        }
    }
}
