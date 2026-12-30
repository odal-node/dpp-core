//! The `textile` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{FibreEntry, Gtin, ProductGroup, ProductGroupData, TextileData};

use super::shared::{Case, svhc};

fn textile_data() -> TextileData {
    TextileData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse("09506000134352").unwrap()),
        fibre_composition: vec![FibreEntry {
            fibre: "cotton".into(),
            pct: 100.0,
            country_of_origin: Some("IN".into()),
        }],
        country_of_origin: "BD".into(),
        care_instructions: "Machine wash 30°C".into(),
        chemical_compliance_standard: "OEKO-TEX 100".into(),
        recycled_content_pct: Some(10.0),
        carbon_footprint_kg_co2e: Some(8.5),
        water_use_litres: Some(2700.0),
        microplastic_shedding_mg_per_wash: Some(11.0),
        repair_score: Some(6.0),
        durability_score: Some(7.0),
        expected_wash_cycles: Some(50),
        country_of_raw_material_origin: Some("IN".into()),
        svhc_substances: Some(vec![svhc()]),
        allergens: None,
        substances_of_concern: None,
        recyclability_class: Some("mono-material".into()),
        end_of_life_instructions: Some("Return to store".into()),
        reuse_condition: None,
        prior_use_cycles: Some(0),
        disassembly_instructions: Some("Remove buttons".into()),
        spare_parts_available: Some(true),
        product_weight_grams: Some(250.0),
        repair_history_url: None,
        repair_count: None,
        pef_score: None,
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Textile,
        ProductGroupData::Textile(Box::new(textile_data())),
        "1.1.0",
        "TextileMaterialDeclaration",
    )
}
