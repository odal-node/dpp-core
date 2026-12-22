//! [`SubmissionTaskData`] — the submission a task processes, and how it fared.

use serde::{Deserialize, Serialize};

/// The submission a registration or correction task processes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionTaskData {
    /// The product group's code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_group: Option<String>,
    /// The sub-group's code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_sub_group: Option<String>,
    /// The registry's identifier for the submission request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_request_id: Option<String>,
    /// How the items fared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing_info: Option<ProcessingInfo>,
}

/// How many items of a submission passed validation.
///
/// The counts do not describe a partial registration: with one item not
/// compliant, none is registered or corrected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessingInfo {
    /// Items in the submission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submitted_items: Option<u32>,
    /// Items that passed validation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compliant_items: Option<u32>,
    /// Items that did not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub non_compliant_items: Option<u32>,
}
