//! The `furniture` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{FurnitureData, Gtin, ProductGroup, ProductGroupData};

use super::shared::{Case, VALID_GTIN, svhc};

fn furniture_data() -> FurnitureData {
    FurnitureData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        product_type: "chair".into(),
        primary_material: "solid-wood".into(),
        country_of_origin: "SE".into(),
        co2e_per_unit_kg: Some(22.0),
        recycled_content_pct: Some(15.0),
        repairability_score: Some(6.5),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://acme.example.com/furniture".into()),
        end_of_life_instructions: Some("Disassemble and recycle wood".into()),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Furniture,
        ProductGroupData::Furniture(furniture_data()),
        "1.0.0",
        "FurnitureProductData",
    )
}
