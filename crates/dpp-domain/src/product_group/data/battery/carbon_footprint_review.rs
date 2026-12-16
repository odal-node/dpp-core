//! [`CarbonFootprintReview`] and [`CarbonFootprintReviewType`] — the review of the study behind a carbon footprint declaration.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::document::DocumentReference;

/// The review of the study behind a carbon footprint declaration.
///
/// Art. 7(1) has the declaration verified by a notified body; the review is what records
/// how and by whom. Every member is optional.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarbonFootprintReview {
    /// The kind of review, from the closed list of the ILCD data format.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_type: Option<CarbonFootprintReviewType>,
    /// The day the review was completed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_date: Option<NaiveDate>,
    /// The name of the body or person that carried out the review, as free text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verifier_name: Option<String>,
    /// The complete review report.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_document: Option<DocumentReference>,
}

/// The kind of review a study went through: the six values of the ILCD data format's type of
/// review, which is a closed list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum CarbonFootprintReviewType {
    /// A reviewer independent of the organisations involved and accredited by an independent
    /// accreditation body.
    AccreditedThirdPartyReview,
    /// A reviewer involved in the work, from the same organisation.
    DependentInternalReview,
    /// A reviewer independent of the organisations involved.
    IndependentExternalReview,
    /// A reviewer not involved in the work, from the same or a legally linked organisation.
    IndependentInternalReview,
    /// A panel of at least three independent reviewers, chaired by an independent external
    /// one.
    IndependentReviewPanel,
    /// The study has not been reviewed.
    NotReviewed,
}
