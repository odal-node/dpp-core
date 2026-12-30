//! The published replies: the 202, a task, and its items.

use super::super::*;

fn task(value: serde_json::Value) -> RegistryTask {
    serde_json::from_value(value).unwrap()
}

/// A finished registration task with `status`, `result` and `code`.
fn finished(status: &str, result: &str, code: &str) -> RegistryTask {
    task(serde_json::json!({
        "taskId": "task-1",
        "taskType": "DPP_REGISTRATION",
        "status": status,
        "submittedAt": "2027-01-02T03:04:05Z",
        "completedAt": "2027-01-02T03:05:00.250Z",
        "outcome": {
            "outcomeResult": result,
            "outcomeMessage": { "code": code, "message": "text for a person" },
        },
    }))
}

#[test]
fn the_accepted_reply_carries_the_task_id() {
    let accepted: AcceptedOperation = serde_json::from_value(serde_json::json!({
        "taskId": "task-1",
        "submittedAt": "2027-01-02T03:04:05Z",
        "taskType": "DPP_REGISTRATION_CORRECTION",
        "correlationId": "corr-1",
        "estimatedPeriodCompletionTime": null,
    }))
    .unwrap();

    assert_eq!(accepted.task_id, "task-1");
    assert_eq!(
        accepted.task_type,
        SubmissionOperation::Correction.task_type()
    );
    assert_eq!(accepted.correlation_id, "corr-1");
    assert_eq!(accepted.estimated_period_completion_time, None);
}

/// The trap the two fields set: a task can finish and have refused everything.
#[test]
fn a_completed_task_succeeded_only_if_its_result_says_so() {
    assert_eq!(
        finished("COMPLETED", "SUCCEEDED", "VERIFIED").succeeded(),
        Some(true)
    );

    let refused = finished("COMPLETED", "FAILED", "REJECTED");
    assert!(refused.status.is_terminal());
    assert_eq!(refused.succeeded(), Some(false));

    let broken = finished("ERROR", "FAILED", "TECHNICAL_ERROR");
    assert_eq!(broken.status, SubmissionOutcome::Error);
    assert_eq!(broken.succeeded(), Some(false));
}

/// `status` and `outcomeResult` spell success differently, and each is written
/// back as it was read.
#[test]
fn a_task_is_written_in_the_published_spellings() {
    for result in ["SUCCEEDED", "FAILED"] {
        let written = serde_json::to_value(finished("COMPLETED", result, "VERIFIED")).unwrap();
        assert_eq!(written["status"], "COMPLETED");
        assert_eq!(written["outcome"]["outcomeResult"], result);
    }
}

/// A list row asked without `extended=true` carries no outcome, and a pending
/// task none either.
#[test]
fn a_page_of_rows_is_read() {
    let page: Page<RegistryTask> = serde_json::from_value(serde_json::json!({
        "page": 0,
        "size": 25,
        "totalElements": 1,
        "content": [{
            "taskId": "task-1",
            "taskType": "DPP_REGISTRATION",
            "status": "PENDING",
            "submittedAt": "2027-01-02T03:04:05Z",
        }],
    }))
    .unwrap();

    assert_eq!(page.total_elements, 1);
    let row = &page.content[0];
    assert_eq!(row.outcome, None);
    assert_eq!(row.specific_task_data, None);
    assert!(!row.status.is_terminal());
    assert_eq!(row.succeeded(), None);
}

/// A result beside a status that is not final is not a result yet.
#[test]
fn a_running_task_has_no_result_whatever_its_outcome_says() {
    let running = finished("PENDING", "SUCCEEDED", "VERIFIED");
    assert!(!running.status.is_terminal());
    assert_eq!(running.succeeded(), None);
}

/// A task that failed did not register anything, whatever its result says, and one that
/// succeeded was not refused.
#[test]
fn a_reply_that_contradicts_itself_has_no_result() {
    for (status, result) in [
        ("ERROR", "SUCCEEDED"),
        ("ERROR", "SUCCESS"),
        ("FAILURE", "SUCCEEDED"),
        ("SUCCESS", "FAILED"),
    ] {
        let task = finished(status, result, "VERIFIED");
        assert!(task.status.is_terminal());
        assert_eq!(task.succeeded(), None, "{status} with {result}");
    }
    assert_eq!(
        finished("ERROR", "FAILED", "TECHNICAL_ERROR").succeeded(),
        Some(false)
    );
}

/// A finished row without an outcome says nothing about the result.
#[test]
fn a_finished_row_without_its_outcome_is_not_read_as_failed() {
    let row = task(serde_json::json!({
        "taskId": "task-1",
        "taskType": "DPP_REGISTRATION",
        "status": "COMPLETED",
        "submittedAt": "2027-01-02T03:04:05Z",
    }));

    assert!(row.status.is_terminal());
    assert_eq!(row.succeeded(), None);
}

#[test]
fn a_detail_carries_the_submission_and_its_counts() {
    let detail = task(serde_json::json!({
        "taskId": "task-1",
        "taskType": "DPP_REGISTRATION",
        "status": "COMPLETED",
        "submittedAt": "2027-01-02T03:04:05Z",
        "specificTaskData": {
            "productGroup": "BATTERIES",
            "productSubGroup": "EVB",
            "submissionRequestId": "req-1",
            "processingInfo": {
                "submittedItems": 50,
                "compliantItems": 49,
                "nonCompliantItems": 1,
            },
        },
    }));

    let data = detail.specific_task_data.unwrap();
    assert_eq!(data.product_sub_group.as_deref(), Some("EVB"));
    assert_eq!(data.processing_info.unwrap().non_compliant_items, Some(1));
}

/// A correction that succeeded: the item names the passport, its registration
/// identifier and the version created.
#[test]
fn a_corrected_item_is_read() {
    let item: RegistryTaskItem = serde_json::from_value(serde_json::json!({
        "taskId": "task-1",
        "taskItemIndex": 0,
        "taskType": "DPP_REGISTRATION_CORRECTION",
        "outcomeMessage": { "code": "ITEM_VERSIONED" },
        "outcomeDetails": [],
        "specificTaskItemData": {
            "uniqueProductIdentifier": "https://id.example.com/dpp/1",
            "uniqueRegistrationIdentifier": "URI-AAAA-BBBB-CCCC-DDDD-EEEE-F",
            "submissionRequestId": "req-1",
            "registrationVersion": 4,
            "streamVersion": 7,
        },
    }))
    .unwrap();

    assert_eq!(item.item_outcome(), Some(ItemOutcome::Versioned));
    let data = item.specific_task_item_data.unwrap();
    assert_eq!(data.registration_version, Some(4));
    assert_eq!(data.stream_version, Some(7));
    let identifier = data.unique_registration_identifier.unwrap();
    assert!(UniqueRegistrationIdentifier::parse(identifier).is_ok());
}

#[test]
fn a_refused_item_says_why() {
    let item: RegistryTaskItem = serde_json::from_value(serde_json::json!({
        "taskId": "task-1",
        "taskItemIndex": 1,
        "taskType": "DPP_REGISTRATION",
        "outcomeMessage": { "code": "ITEM_NON_COMPLIANT", "message": "not resolvable" },
        "outcomeDetails": [{ "code": "UPI_NOT_RESOLVABLE" }],
        "specificTaskItemData": {
            "uniqueProductIdentifier": "https://id.example.com/dpp/2",
            "productGroup": "BATTERIES",
            "submissionRequestId": "req-1",
            "granularity": "item",
        },
    }))
    .unwrap();

    assert_eq!(item.item_outcome(), Some(ItemOutcome::NonCompliant));
    assert_eq!(
        item.outcome_details[0].code.as_deref(),
        Some("UPI_NOT_RESOLVABLE")
    );
    assert_eq!(
        item.specific_task_item_data
            .unwrap()
            .unique_registration_identifier,
        None
    );
}

/// The item example of the API Integration Guide v1.1, chapter 4.3. It has the name the
/// dashboard API gave the granularity before 2.0.0.
#[test]
fn the_granularity_is_read_under_its_older_name_too() {
    let item: RegistryTaskItem = serde_json::from_value(serde_json::json!({
        "taskId": "task_01J1REG001",
        "taskItemIndex": 1,
        "taskType": "DPP_REGISTRATION",
        "outcomeMessage": { "code": "ITEM_NON_COMPLIANT", "message": "UPI not resolvable" },
        "outcomeDetails": [{ "code": "UPI_NOT_RESOLVABLE" }],
        "specificTaskItemData": {
            "uniqueProductIdentifier": "https://example.com/dpp/battery/0002",
            "productGroup": "BATTERIES",
            "productSubGroup": "EVB",
            "submissionRequestId": "reg_01J1REG001",
            "granularityLevel": "item",
        },
    }))
    .unwrap();

    let data = item.specific_task_item_data.unwrap();
    assert_eq!(data.granularity.as_deref(), Some("item"));
    let written = serde_json::to_value(&data).unwrap();
    assert_eq!(written["granularity"], "item");
    assert!(written.get("granularityLevel").is_none());
}

#[test]
fn every_published_item_code_is_read_and_others_are_kept() {
    for (wire, outcome) in [
        ("ITEM_COMPLIANT", ItemOutcome::Compliant),
        ("ITEM_NON_COMPLIANT", ItemOutcome::NonCompliant),
        ("ITEM_VERSIONED", ItemOutcome::Versioned),
        ("NO_EFFECTIVE_CHANGE", ItemOutcome::NoEffectiveChange),
        ("ITEM_HELD", ItemOutcome::Unrecognised("ITEM_HELD".into())),
    ] {
        let read = ItemOutcome::from(wire.to_owned());
        assert_eq!(read, outcome, "{wire}");
        assert_eq!(read.wire_str(), wire);
        assert_eq!(serde_json::to_value(&read).unwrap(), wire);
    }
}
