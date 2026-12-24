//! Iron & Steel (EU ESPR, carbon intensity).

use serde::{Deserialize, Serialize};

use super::common::cross_field::country_error;
use crate::field_error::FieldError;
use crate::identifier::ProductIdentifier;
use crate::product_group::MandatoryContent;
use crate::product_group::SvhcSubstance;
use crate::product_group::payload::ProductGroupPayload;

/// How steel was made, which decides what its carbon intensity can be compared with.
/// A route this build does not know reads as `Other`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum SteelProductionRoute {
    /// Integrated blast furnace / basic oxygen furnace.
    BlastFurnace,
    /// Electric arc furnace, typically secondary.
    ElectricArc,
    /// Direct reduced iron.
    DirectReduction,
    #[serde(other)]
    Other,
}

/// Iron and Steel product group data for EU ESPR carbon intensity reporting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SteelData {
    /// The unique product identifier for the steel product, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// Carbon intensity in tonne CO₂e per tonne of steel produced.
    pub co2e_per_tonne_steel: f64,
    /// Recycled scrap content as a percentage of total input material (0.0–100.0).
    pub recycled_scrap_content_pct: f64,
    /// Steel grade / product category, e.g. `"flat"`, `"long"`, `"tube"`.
    pub product_category: String,
    /// ISO 3166-1 alpha-2 country of production.
    pub country_of_origin: String,
    /// Steel production route — determines carbon intensity calculation basis.
    pub production_route: SteelProductionRoute,
    /// Annual production volume in tonnes (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annual_production_tonnes: Option<f64>,
}

impl ProductGroupPayload for SteelData {
    fn cross_field_errors(&self) -> Vec<FieldError> {
        country_error("countryOfOrigin", &self.country_of_origin)
            .into_iter()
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

    /// The steel grade. Constrained by the `productCategory` enum in this
    /// group's schema rather than by the Rust type, which is the same guarantee
    /// every other validated string field has.
    fn product_category(&self) -> Option<&str> {
        Some(&self.product_category)
    }
}
