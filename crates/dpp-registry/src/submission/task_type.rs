//! [`TaskType`] — what a dashboard task is doing.

use serde::{Deserialize, Serialize};

/// The kind of work a dashboard task does, its `taskType`.
///
/// 📄 **Published**, *DPP Activity Dashboard Service API* 2.0.0. A value outside
/// the four deserialises as [`Unrecognised`](Self::Unrecognised), with the value
/// intact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[non_exhaustive]
pub enum TaskType {
    /// The registration of the passports of a `POST` submission.
    DppRegistration,
    /// The correction of the registration data of a `PUT` submission.
    DppRegistrationCorrection,
    /// The generation of an organisation's verification declaration.
    OrganisationVerificationDeclarationGeneration,
    /// The submission of an organisation's verification declaration.
    OrganisationVerificationSubmission,
    /// A value outside the four above, exactly as the registry sent it.
    Unrecognised(String),
}

impl TaskType {
    /// The wire value, spelled out so a renamed variant cannot change it.
    #[must_use]
    pub fn wire_str(&self) -> &str {
        match self {
            Self::DppRegistration => "DPP_REGISTRATION",
            Self::DppRegistrationCorrection => "DPP_REGISTRATION_CORRECTION",
            Self::OrganisationVerificationDeclarationGeneration => {
                "ORGANISATION_VERIFICATION_DECLARATION_GENERATION"
            }
            Self::OrganisationVerificationSubmission => "ORGANISATION_VERIFICATION_SUBMISSION",
            Self::Unrecognised(value) => value,
        }
    }
}

impl From<String> for TaskType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "DPP_REGISTRATION" => Self::DppRegistration,
            "DPP_REGISTRATION_CORRECTION" => Self::DppRegistrationCorrection,
            "ORGANISATION_VERIFICATION_DECLARATION_GENERATION" => {
                Self::OrganisationVerificationDeclarationGeneration
            }
            "ORGANISATION_VERIFICATION_SUBMISSION" => Self::OrganisationVerificationSubmission,
            _ => Self::Unrecognised(value),
        }
    }
}

impl From<TaskType> for String {
    fn from(task_type: TaskType) -> Self {
        match task_type {
            TaskType::Unrecognised(value) => value,
            known => known.wire_str().to_owned(),
        }
    }
}
