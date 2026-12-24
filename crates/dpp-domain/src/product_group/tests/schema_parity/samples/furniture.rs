//! The fully populated sample of `furniture`.

use super::shared::{gs1_identifier, svhc};
use crate::product_group::*;

pub(super) fn furniture() -> ProductGroupData {
    ProductGroupData::Furniture(FurnitureData {
        product_identifier: gs1_identifier(),
        product_type: "chair".into(),
        primary_material: "solid-wood".into(),
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(9.5),
        recycled_content_pct: Some(20.0),
        repairability_score: Some(7.0),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        end_of_life_instructions: Some("Take back to a collection point".into()),
    })
}
