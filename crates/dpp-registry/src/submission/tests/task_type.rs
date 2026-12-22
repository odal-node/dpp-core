//! The dashboard's task types.

use super::super::*;

/// The four values the published dashboard document gives `taskType`, each read
/// as its own variant and written back as sent.
#[test]
fn every_published_task_type_is_read_and_written_back() {
    for (wire, task_type) in [
        ("DPP_REGISTRATION", TaskType::DppRegistration),
        (
            "DPP_REGISTRATION_CORRECTION",
            TaskType::DppRegistrationCorrection,
        ),
        (
            "ORGANISATION_VERIFICATION_DECLARATION_GENERATION",
            TaskType::OrganisationVerificationDeclarationGeneration,
        ),
        (
            "ORGANISATION_VERIFICATION_SUBMISSION",
            TaskType::OrganisationVerificationSubmission,
        ),
    ] {
        let read: TaskType = serde_json::from_value(wire.into()).unwrap();
        assert_eq!(read, task_type, "{wire}");
        assert_eq!(serde_json::to_value(&read).unwrap(), wire);
    }
}

/// A type added later is kept as sent, so a list holding one still reads.
#[test]
fn a_task_type_outside_the_published_four_is_kept() {
    let read: TaskType = serde_json::from_value("DPP_TRANSFER".into()).unwrap();
    assert_eq!(read, TaskType::Unrecognised("DPP_TRANSFER".into()));
    assert_eq!(serde_json::to_value(&read).unwrap(), "DPP_TRANSFER");
}
