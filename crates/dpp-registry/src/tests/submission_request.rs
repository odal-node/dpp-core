//! The published body of a registration or a correction.

use super::super::*;
use super::common::*;

/// The sample passport, as a battery the registry would take.
fn battery(url: &str) -> RegistrationPayload {
    RegistrationPayload {
        product_group: PRODUCT_GROUP_BATTERIES.into(),
        digital_link_url: url.into(),
        level: RegistrationLevel::new(Granularity::Item)
            .with_model("MODEL-1")
            .with_batch("BATCH-7"),
        ..sample_payload()
    }
}

fn evb() -> Option<ProductSubGroup> {
    Some(ProductSubGroup::new("EVB").unwrap())
}

fn item(url: &str) -> SubmissionItem {
    SubmissionItem::from(&battery(url))
}

/// The body carries the published fields and nothing else of the registration
/// data.
#[test]
fn a_submission_becomes_the_published_body() {
    let submission = RegistrationSubmission::new(vec![
        battery("https://id.example.com/dpp/1"),
        RegistrationPayload {
            level: RegistrationLevel::new(Granularity::Model),
            item_id: None,
            ..battery("https://id.example.com/dpp/2")
        },
    ])
    .unwrap();

    let request = SubmissionRequest::from_submission(&submission, evb()).unwrap();

    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        serde_json::json!({
            "productGroup": "BATTERIES",
            "productSubGroup": "EVB",
            "submissionItems": [
                {
                    "uniqueProductIdentifier": "https://id.example.com/dpp/1",
                    "granularity": "item",
                    "batchIdentifier": "BATCH-7",
                    "modelIdentifier": "MODEL-1",
                },
                {
                    "uniqueProductIdentifier": "https://id.example.com/dpp/2",
                    "granularity": "model",
                },
            ],
        })
    );
    let read: SubmissionRequest =
        serde_json::from_value(serde_json::to_value(&request).unwrap()).unwrap();
    assert_eq!(read, request);
}

#[test]
fn a_battery_submission_needs_a_sub_group() {
    let submission = RegistrationSubmission::single(battery("https://id.example.com/dpp/1"));
    assert_eq!(
        SubmissionRequest::from_submission(&submission, None),
        Err(RegistryValidationError::MissingRequiredField(
            "productSubGroup".into()
        ))
    );
}

/// One request names one group.
#[test]
fn passports_of_two_groups_do_not_share_a_request() {
    let submission = RegistrationSubmission::new(vec![
        battery("https://id.example.com/dpp/1"),
        RegistrationPayload {
            product_group: "TEXTILES".into(),
            ..battery("https://id.example.com/dpp/2")
        },
    ])
    .unwrap();

    assert_eq!(
        SubmissionRequest::from_submission(&submission, evb()),
        Err(RegistryValidationError::MixedProductGroups {
            index: 1,
            first: "BATTERIES".into(),
            other: "TEXTILES".into(),
        })
    );
}

/// A refusal names the item, because the whole request is refused with it.
#[test]
fn an_item_the_schema_would_refuse_is_named() {
    let long = "x".repeat(MAX_ITEM_IDENTIFIER_CHARS + 1);
    for (bad, expected) in [
        (
            SubmissionItem {
                unique_product_identifier: "http://id.example.com/dpp/2".into(),
                ..item("https://id.example.com/dpp/2")
            },
            "must start with https://",
        ),
        (
            SubmissionItem {
                batch_identifier: Some(long.clone()),
                ..item("https://id.example.com/dpp/2")
            },
            "batchIdentifier is 2001 characters",
        ),
        (
            SubmissionItem {
                model_identifier: Some(long),
                ..item("https://id.example.com/dpp/2")
            },
            "modelIdentifier is 2001 characters",
        ),
        (
            SubmissionItem {
                granularity: Granularity::Model,
                ..item("https://id.example.com/dpp/2")
            },
            "a 'model'-level registration must not carry a 'batchIdentifier'",
        ),
        (
            SubmissionItem {
                batch_identifier: Some("  ".into()),
                ..item("https://id.example.com/dpp/2")
            },
            "required field 'batchIdentifier' is empty",
        ),
        (
            SubmissionItem {
                model_identifier: Some(String::new()),
                ..item("https://id.example.com/dpp/2")
            },
            "required field 'modelIdentifier' is empty",
        ),
    ] {
        let request = SubmissionRequest {
            product_group: PRODUCT_GROUP_BATTERIES.into(),
            product_sub_group: evb(),
            submission_items: vec![item("https://id.example.com/dpp/1"), bad],
        };
        let error = request.validate().unwrap_err();
        assert!(
            matches!(
                error,
                RegistryValidationError::SubmissionPassportInvalid { index: 1, .. }
            ),
            "{error}"
        );
        assert!(error.to_string().contains(expected), "{error}");
    }
}

#[test]
fn the_item_count_and_identifiers_are_held_to_the_published_bounds() {
    let request = |submission_items| SubmissionRequest {
        product_group: PRODUCT_GROUP_BATTERIES.into(),
        product_sub_group: evb(),
        submission_items,
    };

    assert_eq!(
        request(vec![]).validate(),
        Err(RegistryValidationError::EmptySubmission)
    );
    let too_many = (0..=MAX_PASSPORTS_PER_SUBMISSION)
        .map(|n| item(&format!("https://id.example.com/dpp/{n}")))
        .collect();
    assert_eq!(
        request(too_many).validate(),
        Err(RegistryValidationError::SubmissionTooLarge {
            count: 101,
            max: 100
        })
    );
    let twice = vec![
        item("https://id.example.com/dpp/1"),
        item("https://id.example.com/dpp/1"),
    ];
    assert_eq!(
        request(twice).validate(),
        Err(RegistryValidationError::DuplicateProductIdentifier {
            first: 0,
            second: 1
        })
    );
}

/// Each limit is the last value accepted, and the identifiers are counted in
/// characters, not bytes.
#[test]
fn a_request_at_the_published_bounds_is_accepted() {
    let request = |submission_items| SubmissionRequest {
        product_group: PRODUCT_GROUP_BATTERIES.into(),
        product_sub_group: evb(),
        submission_items,
    };

    let full = (0..MAX_PASSPORTS_PER_SUBMISSION)
        .map(|n| item(&format!("https://id.example.com/dpp/{n}")))
        .collect();
    assert_eq!(request(full).validate(), Ok(()));

    let longest = "é".repeat(MAX_ITEM_IDENTIFIER_CHARS);
    let longest_item = SubmissionItem {
        batch_identifier: Some(longest.clone()),
        model_identifier: Some(longest),
        ..item("https://id.example.com/dpp/1")
    };
    assert_eq!(request(vec![longest_item]).validate(), Ok(()));
}

/// The method is all that separates a correction from a registration, and each
/// opens its own kind of task.
#[test]
fn a_correction_is_a_put_that_opens_a_correction_task() {
    assert_eq!(SubmissionOperation::Registration.http_method(), "POST");
    assert_eq!(SubmissionOperation::Correction.http_method(), "PUT");
    assert_eq!(
        SubmissionOperation::Registration.task_type(),
        TaskType::DppRegistration
    );
    assert_eq!(
        SubmissionOperation::Correction.task_type(),
        TaskType::DppRegistrationCorrection
    );
}

#[test]
fn a_blank_sub_group_is_not_a_sub_group() {
    for blank in ["", "  "] {
        assert!(ProductSubGroup::new(blank).is_err());
        assert!(serde_json::from_value::<ProductSubGroup>(blank.into()).is_err());
    }
    assert_eq!(ProductSubGroup::new("LMT").unwrap().as_str(), "LMT");
}
