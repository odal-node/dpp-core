//! [`RegistryTask`] — a task on the registry's dashboard.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{SubmissionTaskData, TaskOutcome, TaskType};
use crate::submission::SubmissionOutcome;

/// A task: a row of the list at [`TASKS_PATH`](crate::TASKS_PATH), or the detail
/// at [`TASK_PATH_TEMPLATE`](crate::TASK_PATH_TEMPLATE).
///
/// 📄 **Published**, *DPP Activity Dashboard Service API* 2.0.0. A row is the
/// detail without [`specific_task_data`](Self::specific_task_data).
///
/// # Finished is not succeeded
///
/// [`status`](Self::status) says where processing has got to, and
/// [`TaskOutcome::outcome_result`] what came of it. A `COMPLETED` task can carry
/// `FAILED`: ask [`succeeded`](Self::succeeded).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryTask {
    /// The task's identifier.
    pub task_id: String,
    /// The kind of work.
    pub task_type: TaskType,
    /// Where processing has got to.
    pub status: SubmissionOutcome,
    /// When the task was opened.
    pub submitted_at: DateTime<Utc>,
    /// The correlation identifier of the request that opened it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_id: Option<String>,
    /// Who asked for it, by display name or principal identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    /// The organisation the task belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organisation_id: Option<String>,
    /// When the outcome was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<DateTime<Utc>>,
    /// Written once the task has finished. A list carries it only when asked
    /// with `extended=true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<TaskOutcome>,
    /// The submission the task processes, on the detail of a registration or a
    /// correction. The data of the organisation tasks is not modelled, so for
    /// them every field of it is `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specific_task_data: Option<SubmissionTaskData>,
}

impl RegistryTask {
    /// The business result of a finished task: `Some(true)` for success, which
    /// for a submission means every passport in it was registered or corrected.
    ///
    /// `None` where the result is not known, which is not a failure: the task is
    /// still running, or the reply carries no result, as a list row asked
    /// without `extended=true` does not.
    ///
    /// `Some(false)` is not always the registry refusing the data. A task that
    /// failed technically, with `status` `ERROR`, carries
    /// `outcomeResult: FAILED` too, and `status` tells the two apart.
    ///
    /// A reply that contradicts itself, such as `ERROR` with `SUCCEEDED`, has no
    /// result either: reading it as success would record a registration that may
    /// not exist.
    #[must_use]
    pub fn succeeded(&self) -> Option<bool> {
        use SubmissionOutcome::{Completed, Error, Failure, Success};

        let result = self.outcome.as_ref()?.outcome_result.as_ref()?;
        match (&self.status, result) {
            (Completed | Success, Success) => Some(true),
            (Completed | Error | Failure, Failure) => Some(false),
            _ => None,
        }
    }
}
