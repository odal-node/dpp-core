//! [`SubmissionReceipt`] — the registry's acknowledgement of a submission.

use serde::{Deserialize, Serialize};

use super::{PassportResult, SubmissionOutcome};

/// The registry's acknowledgement of a submission.
///
/// ⚠️ **The field names are ours, and this is not the published reply.** That
/// one is [`AcceptedOperation`](crate::AcceptedOperation), which carries the
/// identifier of the task that processes the submission. The task identifier is
/// the handle to follow a submission by: no published route takes the correlation
/// identifier this type holds, which is for tracing and support.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionReceipt {
    /// The registry's identifier for the submission.
    ///
    /// 👁️ User Guide v1.02: *"Your request will be assigned a correlation ID
    /// and provided a time estimation for the request's validation to be
    /// completed."*
    pub correlation_id: String,
    /// Where the submission has got to.
    pub outcome: SubmissionOutcome,
    /// What the registry reported about each passport, once the submission is
    /// complete.
    ///
    /// Empty while the outcome is [`Pending`](SubmissionOutcome::Pending) or
    /// [`Processing`](SubmissionOutcome::Processing): nothing has been ruled on.
    /// On [`Success`](SubmissionOutcome::Success) each passport carries its
    /// Art. 8(8) registration identifier; on
    /// [`Failure`](SubmissionOutcome::Failure) the passports that failed carry
    /// their error code, and none carries an identifier, because a refused
    /// submission produces no records. See [`PassportResult`] for why a result
    /// is matched by identifier and never by position.
    ///
    /// 👁️ In the registry's web client (2026-10-14) these are the task's
    /// `resultPayload.report.itemDetails`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<PassportResult>,
}

impl SubmissionReceipt {
    /// The result for the passport submitted under `unique_product_identifier`,
    /// if the registry reported one.
    ///
    /// `None` is not a verdict. A failure report lists only the passports that
    /// failed, so a passport absent from it was refused with the rest of the
    /// submission and has no error of its own to show.
    #[must_use]
    pub fn result_for(&self, unique_product_identifier: &str) -> Option<&PassportResult> {
        self.results
            .iter()
            .find(|result| result.unique_product_identifier == unique_product_identifier)
    }
}
