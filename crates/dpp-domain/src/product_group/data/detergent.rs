//! Detergents & Surfactants (EU 2026/405, mandate 2029).

use serde::{Deserialize, Serialize};

use crate::identifier::ProductIdentifier;
use crate::product_group::{SvhcSubstance, payload::ProductGroupPayload};

/// A single surfactant ingredient in a detergent product.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SurfactantEntry {
    /// INCI or IUPAC name of the surfactant.
    pub name: String,
    /// Whether the surfactant meets the biodegradability requirements of Regulation (EU)
    /// 2026/405, Annex I Part A. Art. 4(1) requires it from 23 September 2029, but not of
    /// an active substance used as a disinfectant (Art. 4(2)), so `false` can be right.
    pub biodegradable: bool,
    /// Concentration band per EU detergent labelling convention (Annex VII of 2026/405):
    /// `"<5%"`, `"5-15%"`, `"15-30%"`, or `">=30%"` weight/weight.
    pub concentration_band: String,
    /// CAS Registry Number if applicable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cas_number: Option<String>,
}

/// Detergent and surfactant product group data for EU Regulation 2026/405 DPP compliance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DetergentData {
    /// The unique product identifier for the detergent product, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// Product type, e.g. `"laundry"`, `"dishwashing"`, `"surface-cleaner"`, `"personal-care"`, `"other"`.
    pub product_type: String,
    /// Physical format, e.g. `"liquid"`, `"powder"`, `"tablet"`, `"gel"`, `"concentrate"`.
    pub format: String,
    /// List of surfactants in the product formulation.
    pub surfactants: Vec<SurfactantEntry>,
    /// ISO 3166-1 alpha-2 country of manufacture.
    pub country_of_origin: String,

    /// Carbon footprint in kg CO₂e per product unit (bottle or pack).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub co2e_per_unit_kg: Option<f64>,
    /// Whether the primary packaging is recyclable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packaging_recyclable: Option<bool>,
    /// Recommended dosage in millilitres (or grams for powder).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recommended_dosage_ml: Option<f64>,
    /// Whether all surfactants are readily biodegradable (convenience summary flag).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub biodegradable: Option<bool>,
}

impl ProductGroupPayload for DetergentData {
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

    /// This act's schema declares no substances-of-concern field. Detergent
    /// hazards are carried by the surfactant and ingredient fields instead.
    fn svhc_substances(&self) -> Option<&[SvhcSubstance]> {
        None
    }

    /// The detergent product type. Constrained by the `productType` enum in
    /// this group's schema. Not [`Self::format`](DetergentData::format), which
    /// is the physical presentation of the same product type.
    fn product_category(&self) -> Option<&str> {
        Some(&self.product_type)
    }
}
