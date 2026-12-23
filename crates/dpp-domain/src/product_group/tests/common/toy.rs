//! A schema-valid instance of `toy`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_toy_data() -> ProductGroupData {
    ProductGroupData::Toy(ToyData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        age_group: "3-6".into(),
        primary_material: "wood".into(),
        ce_marking: true,
        country_of_origin: "DE".into(),
        svhc_substances: None,
        contains_battery: Some(false),
        repairability_info: None,
    })
}
