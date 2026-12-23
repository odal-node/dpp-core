//! Aluminium (EU ESPR Working Plan 2025-2030, indicative adoption 2027; CBAM-aligned).

use serde::{Deserialize, Serialize};

use super::common::cross_field::country_error;
use crate::field_error::FieldError;
use crate::identifier::ProductIdentifier;
use crate::product_group::MandatoryContent;
use crate::product_group::SvhcSubstance;
use crate::product_group::payload::ProductGroupPayload;

/// How aluminium was made, which decides what its carbon intensity can be compared with.
/// A route this build does not know reads as `Other`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum AluminiumProductionRoute {
    /// Hall-Héroult electrolysis.
    Primary,
    /// Scrap that was remelted.
    SecondaryRecycled,
    /// Both.
    Mixed,
    #[serde(other)]
    Other,
}

/// Aluminium product group data for EU ESPR carbon intensity reporting.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AluminiumData {
    /// The unique product identifier for the aluminium product, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// Alloy series designation, e.g. `"1xxx"`, `"3xxx"`, `"5xxx"`, `"6xxx"`.
    pub alloy_grade: String,
    /// Aluminium production route — determines carbon intensity calculation basis.
    pub production_route: AluminiumProductionRoute,
    /// Carbon intensity in kg CO₂e per tonne of aluminium produced.
    pub co2e_per_tonne_kg: f64,
    /// Recycled scrap content as a percentage of total input (0.0–100.0).
    pub recycled_content_pct: f64,
    /// ISO 3166-1 alpha-2 country of primary production.
    pub country_of_origin: String,
    /// Annual production volume in tonnes (optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annual_production_tonnes: Option<f64>,
}

impl ProductGroupPayload for AluminiumData {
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

    /// This group models no product category.
    ///
    /// The catalog declared `primary`, `secondary-recycled` and `mixed` under
    /// `productCategories` until they were removed, and they were never
    /// categories — they are three of the seven [`AluminiumProductionRoute`] variants,
    /// copied from this group's `productionRoute` schema enum. How metal was
    /// made is a different axis from what the product is, and answering with
    /// the route would let a credential scoped to a *category* be satisfied by
    /// a *process*.
    ///
    /// They survived because the catalog-versus-schema drift guard was pointed
    /// at `productionRoute`, so it confirmed the values were legal — of the
    /// wrong property. No act defines an aluminium category axis, so the
    /// catalog now declares none and this answer agrees with it.
    fn product_category(&self) -> Option<&str> {
        None
    }
}
