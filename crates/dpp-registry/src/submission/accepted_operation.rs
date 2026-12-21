//! [`AcceptedOperation`] — the registry's **202** reply to a submission.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::TaskType;

/// What the registry answers an accepted submission with: the task that will
/// process it.
///
/// 📄 **Published** as `AcceptedAsyncOperation`. Acceptance says nothing about
/// any passport in the request. The outcome is the task's, read at
/// [`TASK_PATH_TEMPLATE`](crate::TASK_PATH_TEMPLATE) under
/// [`task_id`](Self::task_id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptedOperation {
    /// The task's identifier, which the task routes take.
    pub task_id: String,
    /// When the request was accepted.
    pub submitted_at: DateTime<Utc>,
    /// The kind of task opened.
    pub task_type: TaskType,
    /// The correlation identifier in effect, for a support request.
    pub correlation_id: String,
    /// How long the registry expects the task to take, as an ISO 8601 duration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated_period_completion_time: Option<String>,
    /// When the task last changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<DateTime<Utc>>,
}
