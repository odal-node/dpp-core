//! A schema-valid instance of `steel`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_steel_data() -> ProductGroupData {
    ProductGroupData::Steel(SteelData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        co2e_per_tonne_steel: 1.8,
        recycled_scrap_content_pct: 35.0,
        product_category: "flat".into(),
        country_of_origin: "DE".into(),
        production_route: SteelProductionRoute::ElectricArc,
        annual_production_tonnes: None,
    })
}
