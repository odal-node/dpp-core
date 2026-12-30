//! A schema-valid instance of `construction`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_construction_data() -> ProductGroupData {
    ProductGroupData::Construction(ConstructionData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        product_family: "cement".into(),
        country_of_origin: "DE".into(),
        co2e_per_functional_unit_kg: 0.8,
        functional_unit: "per tonne".into(),
        recycled_content_pct: None,
        epd_url: None,
        ce_marking: Some(true),
    })
}
