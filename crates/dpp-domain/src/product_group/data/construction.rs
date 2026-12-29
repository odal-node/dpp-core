//! Construction Products (EU CPR 2024/3110 Art. 75; undated until its delegated act is adopted).

use serde::{Deserialize, Serialize};

use super::common::cross_field::{country_error, link_error};
use crate::field_error::FieldError;
use crate::identifier::ProductIdentifier;
use crate::product_group::MandatoryContent;
use crate::product_group::{SvhcSubstance, payload::ProductGroupPayload};

/// Construction products product group data for EU CPR 2024/3110 compliance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConstructionData {
    /// The unique product identifier for the construction product, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// Product family, e.g. `"cement"`, `"concrete"`, `"structural-steel"`, `"glass"`.
    pub product_family: String,
    /// ISO 3166-1 alpha-2 country of manufacture.
    pub country_of_origin: String,
    /// Carbon footprint in kg CO₂e per functional unit.
    pub co2e_per_functional_unit_kg: f64,
    /// Description of the functional unit (e.g., `"per tonne"`, `"per m²"`, `"per m³"`).
    pub functional_unit: String,

    /// Recycled content as a percentage of total input material (0.0–100.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycled_content_pct: Option<f64>,
    /// URL to the Environmental Product Declaration (EPD).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epd_url: Option<String>,
    /// Whether the product carries CE marking under EU CPR.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ce_marking: Option<bool>,
}

impl ProductGroupPayload for ConstructionData {
    fn cross_field_errors(&self) -> Vec<FieldError> {
        country_error("countryOfOrigin", &self.country_of_origin)
            .into_iter()
            .chain(link_error("epdUrl", self.epd_url.as_deref()))
            .collect()
    }

    /// This act has no list of what a passport must state yet.
    fn mandatory_content(&self) -> Option<&dyn MandatoryContent> {
        None
    }

    /// This act's data names no economic operator or facility by identifier.
    fn actor_identifiers(&self) -> Vec<(&'static str, &crate::identifier::ActorIdentifier)> {
        Vec::new()
    }

    fn product_identifier(&self) -> Option<&ProductIdentifier> {
        Some(&self.product_identifier)
    }

    /// This act defines no model identifier.
    fn model_identifier(&self) -> Option<&str> {
        None
    }

    /// This act's schema declares no substances-of-concern field.
    fn svhc_substances(&self) -> Option<&[SvhcSubstance]> {
        None
    }

    /// CPR calls this axis the product family; it is this group's category.
    /// Constrained by the `productFamily` enum in this group's schema.
    fn product_category(&self) -> Option<&str> {
        Some(&self.product_family)
    }
}
