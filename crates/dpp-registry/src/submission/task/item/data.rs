//! [`SubmissionItemData`] — the identifiers of one item of a submission.

use serde::{Deserialize, Serialize};

/// The identifiers of one item of a registration or a correction.
///
/// Which fields are present depends on the task and on whether the submission
/// succeeded, so all are optional here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionItemData {
    /// The URL the passport was submitted under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_product_identifier: Option<String>,
    /// The registry's identifier for the passport. On a registration it is
    /// present only when the whole submission succeeded.
    ///
    /// Carried as sent. Read it with
    /// [`UniqueRegistrationIdentifier::parse`](crate::UniqueRegistrationIdentifier::parse)
    /// before putting it in a route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unique_registration_identifier: Option<String>,
    /// The registration version the task created: `1` for a registration, `2`
    /// or more for a correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registration_version: Option<u32>,
    /// Where the version sits in the registry's event stream, on a correction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream_version: Option<u64>,
    /// The registry's identifier for the submission request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_request_id: Option<String>,
    /// The product group's code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_group: Option<String>,
    /// The sub-group's code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_sub_group: Option<String>,
    /// The granularity, as the registry determined it.
    ///
    /// Read under `granularityLevel` too. The dashboard API 2.0.0 renamed the
    /// member, and the API Integration Guide v1.1 still shows the older name.
    #[serde(
        default,
        alias = "granularityLevel",
        skip_serializing_if = "Option::is_none"
    )]
    pub granularity: Option<String>,
    /// The batch identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_identifier: Option<String>,
    /// The model identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_identifier: Option<String>,
}
