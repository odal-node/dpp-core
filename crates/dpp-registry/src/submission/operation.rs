//! [`SubmissionOperation`] — registering passports, or correcting registered
//! ones.

use super::TaskType;

/// What a [`SubmissionRequest`](crate::SubmissionRequest) is sent to do.
///
/// 📄 **Published**: both go to
/// [`SUBMISSION_PATH`](crate::SUBMISSION_PATH) with the same body, and the
/// method says which. Each opens a task of its own type, and idempotency keys
/// are not shared between the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmissionOperation {
    /// Register passports that are new to the registry.
    Registration,
    /// Correct the registration data of passports already registered by the
    /// caller's organisation.
    Correction,
}

impl SubmissionOperation {
    /// The HTTP method.
    #[must_use]
    pub const fn http_method(self) -> &'static str {
        match self {
            Self::Registration => "POST",
            Self::Correction => "PUT",
        }
    }

    /// The type of the task an accepted request opens.
    #[must_use]
    pub fn task_type(self) -> TaskType {
        match self {
            Self::Registration => TaskType::DppRegistration,
            Self::Correction => TaskType::DppRegistrationCorrection,
        }
    }
}
