//! [`AnnexIField`] — a label and what is written beside it.

use serde::{Deserialize, Serialize};

/// One labelled row of Annex I, Section 2: a heading and its already formatted
/// value.
///
/// The header block is made of these (name, identifier, type of identifier, type
/// of disclosure, the two dates), and so are the two narrative rows at the foot of
/// the table, "Measures taken to prevent the destruction of unsold consumer
/// products" and "Measures planned to prevent the destruction of unsold consumer
/// products".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnexIField {
    /// The act's wording for the row, with its note letter where it has one.
    pub label: String,
    /// What the discloser wrote, formatted as Annex I requires.
    pub value: String,
}

impl AnnexIField {
    pub(super) fn new(label: &str, value: impl Into<String>) -> Self {
        Self {
            label: label.to_owned(),
            value: value.into(),
        }
    }
}
