//! A schema-valid instance of `mattress`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_mattress_data() -> ProductGroupData {
    ProductGroupData::Mattress(MattressData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        primary_material: "upholstered".into(),
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: None,
        recycled_content_pct: None,
        repairability_score: None,
        svhc_substances: None,
        disassembly_instructions_url: None,
        end_of_life_instructions: None,
    })
}
