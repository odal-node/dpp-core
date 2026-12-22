//! [`TaskMessage`] — a code and its text, as a task and its items carry them.

use serde::{Deserialize, Serialize};

/// A code for a program and a text for a person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskMessage {
    /// The stable code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The text to show.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
