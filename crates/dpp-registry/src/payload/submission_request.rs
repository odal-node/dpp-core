//! [`SubmissionRequest`] — the body of a registration or a correction, as the
//! registry's published API takes it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::registration_payload::{RegistrationPayload, check_product_identifier};
use crate::error::RegistryValidationError;
use crate::granularity::{Granularity, RegistrationLevel};
use crate::product_groups::{PRODUCT_GROUP_BATTERIES, ProductSubGroup};
use crate::submission::{
    MAX_ITEM_IDENTIFIER_CHARS, MAX_PASSPORTS_PER_SUBMISSION, RegistrationSubmission,
};

/// The JSON body of [`SUBMISSION_PATH`](crate::SUBMISSION_PATH), for `POST` and
/// `PUT` alike (see [`SubmissionOperation`](crate::SubmissionOperation)).
///
/// 📄 **Published**, *DPP Registry Service API* 2.0.0, as
/// `DPPRegistrationSubmissionRequest`: one product group, its sub-group, and
/// between 1 and 100 items. The document defines one variant, for `BATTERIES`,
/// which requires the sub-group. Other groups are not described yet, so nothing
/// more is asked of them here.
///
/// # What it leaves out
///
/// A [`RegistrationPayload`] carries more than this body takes: the facility and
/// operator identifiers, the commodity code, the back-up and its provider, the
/// schema version, the signature and the publication time. The published request
/// has no field for them, so they are not sent.
///
/// # A correction states everything
///
/// Under `PUT`, `uniqueProductIdentifier` names the registered passport and
/// cannot change, and the other fields are the whole of its registration data
/// afterwards, not a patch. An item whose registration data and passport are
/// both identical to the registered version is refused (`NO_EFFECTIVE_CHANGE`),
/// and the whole request with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionRequest {
    /// The registry's code for the product group, as `BATTERIES`.
    pub product_group: String,
    /// The sub-group, which batteries require.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_sub_group: Option<ProductSubGroup>,
    /// The items, which are accepted or refused together.
    pub submission_items: Vec<SubmissionItem>,
}

impl SubmissionRequest {
    /// The body that sends `submission` under `product_sub_group`.
    ///
    /// The sub-group is the caller's: a registration payload does not carry one,
    /// and the valid codes are the registry's, listed at
    /// [`PRODUCT_GROUPS_PATH`](crate::PRODUCT_GROUPS_PATH).
    ///
    /// Only what the body carries is checked.
    /// [`RegistrationSubmission::validate`] checks the rest of the registration
    /// data.
    ///
    /// # Errors
    ///
    /// [`RegistryValidationError::MixedProductGroups`] where the passports name
    /// more than one group, and whatever [`validate`](Self::validate) refuses.
    pub fn from_submission(
        submission: &RegistrationSubmission,
        product_sub_group: Option<ProductSubGroup>,
    ) -> Result<Self, RegistryValidationError> {
        let passports = submission.passports();
        // A submission holds at least one passport, by construction.
        let first = &passports[0].product_group;
        if let Some((index, other)) = passports
            .iter()
            .enumerate()
            .find(|(_, passport)| passport.product_group != *first)
        {
            return Err(RegistryValidationError::MixedProductGroups {
                index,
                first: first.clone(),
                other: other.product_group.clone(),
            });
        }
        let request = Self {
            product_group: first.clone(),
            product_sub_group,
            submission_items: passports.iter().map(SubmissionItem::from).collect(),
        };
        request.validate()?;
        Ok(request)
    }

    /// Check what the published schema, and the registry's one-identifier rule,
    /// would refuse.
    ///
    /// # Errors
    ///
    /// [`RegistryValidationError::EmptySubmission`] or
    /// [`SubmissionTooLarge`](RegistryValidationError::SubmissionTooLarge) for
    /// the number of items;
    /// [`MissingRequiredField`](RegistryValidationError::MissingRequiredField)
    /// for an empty group, or a batteries request with no sub-group;
    /// [`SubmissionPassportInvalid`](RegistryValidationError::SubmissionPassportInvalid),
    /// naming the item, for one [`SubmissionItem::validate`] refuses; and
    /// [`DuplicateProductIdentifier`](RegistryValidationError::DuplicateProductIdentifier)
    /// for two items under one identifier.
    pub fn validate(&self) -> Result<(), RegistryValidationError> {
        if self.submission_items.is_empty() {
            return Err(RegistryValidationError::EmptySubmission);
        }
        if self.submission_items.len() > MAX_PASSPORTS_PER_SUBMISSION {
            return Err(RegistryValidationError::SubmissionTooLarge {
                count: self.submission_items.len(),
                max: MAX_PASSPORTS_PER_SUBMISSION,
            });
        }
        if self.product_group.is_empty() {
            return Err(RegistryValidationError::MissingRequiredField(
                "productGroup".into(),
            ));
        }
        if self.product_group == PRODUCT_GROUP_BATTERIES && self.product_sub_group.is_none() {
            return Err(RegistryValidationError::MissingRequiredField(
                "productSubGroup".into(),
            ));
        }
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for (index, item) in self.submission_items.iter().enumerate() {
            item.validate().map_err(|cause| {
                RegistryValidationError::SubmissionPassportInvalid {
                    index,
                    cause: Box::new(cause),
                }
            })?;
            if let Some(first) = seen.insert(&item.unique_product_identifier, index) {
                return Err(RegistryValidationError::DuplicateProductIdentifier {
                    first,
                    second: index,
                });
            }
        }
        Ok(())
    }
}

/// One item of a [`SubmissionRequest`]: a passport to register or correct.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmissionItem {
    /// The `https://` URL the registry reads the passport from.
    pub unique_product_identifier: String,
    /// The level the passport is registered at.
    pub granularity: Granularity,
    /// The batch identifier, where the product has one and the level is batch or
    /// item.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_identifier: Option<String>,
    /// The model identifier, where the product has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_identifier: Option<String>,
}

impl SubmissionItem {
    /// Check the identifier and the two linked identifiers.
    ///
    /// The specification makes `batchIdentifier` and `modelIdentifier`
    /// conditional on the granularity and does not state the condition. The
    /// rules applied are those of IR (EU) 2026/1778 Art. 8(4) and 8(5), as
    /// [`RegistrationLevel::validate`] reads them.
    ///
    /// # Errors
    ///
    /// What [`RegistrationPayload::validate`] refuses about a unique product
    /// identifier, what [`RegistrationLevel::validate`] refuses, naming
    /// `modelIdentifier` and `batchIdentifier` as this body does, and
    /// [`RegistryValidationError::IdentifierTooLong`].
    pub fn validate(&self) -> Result<(), RegistryValidationError> {
        check_product_identifier(&self.unique_product_identifier)?;
        RegistrationLevel {
            granularity: self.granularity,
            model_id: self.model_identifier.clone(),
            batch_id: self.batch_identifier.clone(),
        }
        .validate_named("modelIdentifier", "batchIdentifier")?;
        for (field, value) in [
            ("batchIdentifier", &self.batch_identifier),
            ("modelIdentifier", &self.model_identifier),
        ] {
            let chars = value.as_ref().map_or(0, |value| value.chars().count());
            if chars > MAX_ITEM_IDENTIFIER_CHARS {
                return Err(RegistryValidationError::IdentifierTooLong {
                    field,
                    chars,
                    max: MAX_ITEM_IDENTIFIER_CHARS,
                });
            }
        }
        Ok(())
    }
}

impl From<&RegistrationPayload> for SubmissionItem {
    fn from(passport: &RegistrationPayload) -> Self {
        Self {
            unique_product_identifier: passport.digital_link_url.clone(),
            granularity: passport.level.granularity,
            batch_identifier: passport.level.batch_id.clone(),
            model_identifier: passport.level.model_id.clone(),
        }
    }
}
