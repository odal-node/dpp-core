//! The fully populated sample of `mattress`.

use super::shared::{gs1_identifier, svhc};
use crate::product_group::*;

pub(super) fn mattress() -> ProductGroupData {
    ProductGroupData::Mattress(MattressData {
        product_identifier: gs1_identifier(),
        primary_material: "upholstered".into(),
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(14.0),
        recycled_content_pct: Some(8.0),
        repairability_score: Some(6.0),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        end_of_life_instructions: Some("Take back to a collection point".into()),
    })
}
