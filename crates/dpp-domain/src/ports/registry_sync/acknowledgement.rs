//! [`SubmissionAcknowledgement`] — what the registry says when a passport is submitted.

use serde::{Deserialize, Serialize};

/// The registry's answer to a submission: accepted for validation, never yet a
/// registration.
///
/// IR (EU) 2026/1778 Art. 8(7) has the registry check a submission after it
/// arrives, and Art. 8(8) generates the registration identifier only after that
/// check succeeds. What a submission gets back at once is therefore a handle on
/// the check, the identifier of the **task** that processes it, and the verdict
/// is read later with
/// [`check_submission`](super::RegistrySyncPort::check_submission).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[non_exhaustive]
pub enum SubmissionAcknowledgement {
    /// The registry accepted the submission and opened a task for it.
    ///
    /// Also the answer to a repeat: the same key with the same content is
    /// answered with the task accepted the first time, and creates no new work.
    /// A caller whose first answer was lost therefore submits the same request
    /// again and holds the handle after all.
    #[serde(rename_all = "camelCase")]
    Accepted {
        /// The identifier of the task to poll the submission by (`taskId`).
        ///
        /// Not the correlation identifier the registry also returns. That one is
        /// for tracing and support, and no published route takes it.
        task_id: String,
    },
    /// The registry refused the submission because its key was already used with
    /// different content, and created nothing.
    ///
    /// 🚨 **This submission is not with the registry.** An earlier one under the
    /// same key is, and its content was another: the request changed between two
    /// attempts, or one key served two requests. Sending it again under the same
    /// key gets the same answer.
    ///
    /// The earlier submission may have registered this passport, so a caller
    /// looks for it with
    /// [`find_submission`](super::RegistrySyncPort::find_submission) before it
    /// submits the content under a new key.
    KeyReused,
}
