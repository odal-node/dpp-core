//! Mattress (EU ESPR Working Plan 2025-2030, indicative adoption 2029).

use serde::{Deserialize, Serialize};

use super::common::SvhcSubstance;
use super::common::cross_field::{country_error, link_error, svhc_error};
use crate::field_error::FieldError;
use crate::identifier::ProductIdentifier;
use crate::product_group::MandatoryContent;
use crate::product_group::payload::ProductGroupPayload;

/// Mattress product-group data for EU ESPR DPP compliance.
///
/// # Why this is not a furniture category
///
/// ESPR Art. 18's statutory priority list reads "furniture, **including**
/// mattresses", and mattresses were carried here as a `productType` value on
/// [`FurnitureData`](super::furniture::FurnitureData). The 2025-2030 working
/// plan then selected the two separately — different ranking, different
/// indicative adoption year — so they will be regulated by different delegated
/// acts on different timetables, and a passport cannot be governed by "half of
/// furniture's act".
///
/// The grouping changing between a framework and its own working plan is the
/// clearest available evidence that product group is a decision each act makes,
/// not a taxonomy that can be fixed once and read off.
///
/// # Why the fields are furniture's
///
/// This is furniture's field set with `product_type` removed — a mattress is the
/// product type — and **nothing added**. No delegated act exists for mattresses,
/// so any mattress-specific field (core construction, firmness, fire-retardant
/// treatment) would be invented rather than read from a text. They can be added
/// when there is something to read.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MattressData {
    /// The unique product identifier for the mattress, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// Primary material, e.g. `"solid-wood"`, `"metal"`, `"upholstered"`, `"mixed"`.
    pub primary_material: String,
    /// ISO 3166-1 alpha-2 country of manufacture.
    pub country_of_origin: String,

    /// Carbon footprint in kg CO₂e per unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub co2e_per_unit_kg: Option<f64>,
    /// Recycled content as a percentage of total weight (0.0–100.0).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycled_content_pct: Option<f64>,
    /// Repairability score (0.0–10.0, non-regulatory heuristic — not EN 45554 / EU 2023/1669).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repairability_score: Option<f64>,
    /// SVHC substances present above 0.1% w/w per REACH Article 33.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub svhc_substances: Option<Vec<SvhcSubstance>>,
    /// URL to disassembly / deconstruction instructions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disassembly_instructions_url: Option<String>,
    /// End-of-life disposal or recycling instructions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_of_life_instructions: Option<String>,
}

impl ProductGroupPayload for MattressData {
    fn cross_field_errors(&self) -> Vec<FieldError> {
        let country = country_error("countryOfOrigin", &self.country_of_origin);
        let svhc = svhc_error(self.svhc_substances.as_deref());
        let link = link_error(
            "disassemblyInstructionsUrl",
            self.disassembly_instructions_url.as_deref(),
        );
        country.into_iter().chain(svhc).chain(link).collect()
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

    /// This group's schema carries a REACH candidate-list declaration.
    fn svhc_substances(&self) -> Option<&[SvhcSubstance]> {
        self.svhc_substances.as_deref()
    }

    /// A mattress is the product type — which is why this group's field set is
    /// furniture's with `product_type` removed. The catalog declares no
    /// categories here, and the two agree.
    fn product_category(&self) -> Option<&str> {
        None
    }
}
