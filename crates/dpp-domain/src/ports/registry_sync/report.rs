//! [`SubmissionReport`] — what became of one submitted passport.

use serde::{Deserialize, Serialize};

/// What the registry reports about a submitted passport, read by the identifier
/// of the task that processes the submission.
///
/// One variant per thing a caller does next: keep polling, record the
/// registration, show the refusal, submit again, or keep polling while saying
/// the registry reported something unrecognised. A registration identifier
/// exists only on [`Registered`](Self::Registered) and a reason only on
/// [`Refused`](Self::Refused) and [`Failed`](Self::Failed), so neither can be
/// read off a submission that has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "outcome")]
#[non_exhaustive]
pub enum SubmissionReport {
    /// The registry has not finished checking the submission.
    Processing,
    /// The submission succeeded and the passport is registered.
    #[serde(rename_all = "camelCase")]
    Registered {
        /// The identifier the registry generated for the passport — IR (EU)
        /// 2026/1778 Art. 8(8) — and the one every later call names it by.
        registration_id: String,
    },
    /// The submission was refused.
    ///
    /// A submission is refused as a whole, so a passport can be refused for
    /// another passport's fault. `reason` is what the registry said, or says
    /// that it said nothing about this passport.
    Refused {
        /// The registry's description of the refusal.
        reason: String,
    },
    /// The registry could not process the submission, and ruled on nothing.
    ///
    /// A technical failure, published as a task whose status is `ERROR`. Its
    /// business result reads `FAILED`, as a refused submission's does, so an
    /// adapter reads the status to tell the two apart: reporting this as
    /// [`Refused`](Self::Refused) sends an operator to correct data the registry
    /// found no fault with.
    ///
    /// Terminal: the task is finished and polling it changes nothing. The
    /// passport can be submitted again, under a **new**
    /// [`request_id`](super::RegistrationRequest::request_id), because the old
    /// key is answered with this same task.
    Failed {
        /// The registry's description of the failure.
        reason: String,
    },
    /// The registry reported a state this crate has no name for.
    ///
    /// Not a verdict. Reading it as `Refused` would discard a submission that
    /// may have succeeded, and as `Registered` would record a registration that
    /// may not exist, so a caller keeps polling and shows the state as given.
    Unrecognised {
        /// The state exactly as the registry reported it.
        state: String,
    },
}

impl SubmissionReport {
    /// Whether the registry has finished with the submission, so polling can
    /// stop.
    ///
    /// Not whether it has ruled. [`Failed`](Self::Failed) ends polling and
    /// decides nothing, so the passport is still unregistered and needs a new
    /// attempt. A caller that records a decision matches the variant.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Registered { .. } | Self::Refused { .. } | Self::Failed { .. }
        )
    }
}
