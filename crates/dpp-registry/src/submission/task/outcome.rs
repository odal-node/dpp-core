//! [`TaskOutcome`] — what came of a finished task.

use serde::{Deserialize, Serialize, Serializer};

use super::TaskMessage;
use crate::submission::SubmissionOutcome;

/// What came of a finished task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskOutcome {
    /// The business result, `SUCCEEDED` or `FAILED`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "published_result"
    )]
    pub outcome_result: Option<SubmissionOutcome>,
    /// Why. Where the status is `ERROR` this is the technical reason, as
    /// `TECHNICAL_ERROR` or `TOO_MANY_PARALLEL_MODIFICATIONS`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome_message: Option<TaskMessage>,
}

/// Writes a business result as the published `outcomeResult` spells it, which is
/// not how [`SubmissionOutcome`] writes a `status`.
fn published_result<S: Serializer>(
    result: &Option<SubmissionOutcome>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match result {
        Some(SubmissionOutcome::Success) => serializer.serialize_str("SUCCEEDED"),
        Some(SubmissionOutcome::Failure) => serializer.serialize_str("FAILED"),
        Some(other) => serializer.serialize_str(other.wire_str()),
        None => serializer.serialize_none(),
    }
}
