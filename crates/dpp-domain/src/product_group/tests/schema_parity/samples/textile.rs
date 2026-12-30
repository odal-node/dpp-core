//! The fully populated sample of `textile`.

use super::shared::{gs1_identifier, svhc};
use crate::product_group::*;

pub(super) fn textile() -> ProductGroupData {
    ProductGroupData::Textile(Box::new(TextileData {
        product_identifier: gs1_identifier(),
        fibre_composition: vec![
            FibreEntry {
                fibre: "cotton".into(),
                pct: 60.0,
                country_of_origin: Some("IN".into()),
            },
            FibreEntry {
                fibre: "polyester".into(),
                pct: 40.0,
                country_of_origin: Some("CN".into()),
            },
        ],
        country_of_origin: "BD".into(),
        care_instructions: "Machine wash 40C".into(),
        chemical_compliance_standard: "OEKO-TEX 100".into(),
        recycled_content_pct: Some(15.0),
        carbon_footprint_kg_co2e: Some(4.2),
        water_use_litres: Some(120.0),
        microplastic_shedding_mg_per_wash: Some(45.0),
        repair_score: Some(6.0),
        durability_score: Some(7.0),
        expected_wash_cycles: Some(60),
        country_of_raw_material_origin: Some("IN".into()),
        svhc_substances: Some(vec![svhc()]),
        allergens: Some(vec!["nickel".into()]),
        substances_of_concern: Some(vec!["azo dyes".into()]),
        recyclability_class: Some("B".into()),
        end_of_life_instructions: Some("Return to a textile collection point".into()),
        reuse_condition: Some("good".into()),
        prior_use_cycles: Some(0),
        disassembly_instructions: Some("Remove the label".into()),
        spare_parts_available: Some(true),
        product_weight_grams: Some(250.0),
        repair_history_url: Some("https://example.com/repairs".into()),
        repair_count: Some(1),
        pef_score: Some(0.03),
    }))
}
