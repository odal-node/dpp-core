//! A schema-valid instance of `aluminium`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_aluminium_data() -> ProductGroupData {
    ProductGroupData::Aluminium(AluminiumData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        alloy_grade: "6xxx".into(),
        production_route: AluminiumProductionRoute::SecondaryRecycled,
        co2e_per_tonne_kg: 1200.0,
        recycled_content_pct: 60.0,
        country_of_origin: "DE".into(),
        annual_production_tonnes: None,
    })
}
