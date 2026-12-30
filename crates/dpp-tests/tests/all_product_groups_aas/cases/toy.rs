//! The `toy` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{Gtin, ProductGroup, ProductGroupData, ToyData};

use super::shared::{Case, VALID_GTIN, svhc};

fn toy_data() -> ToyData {
    ToyData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        age_group: "3-6".into(),
        primary_material: "wood".into(),
        ce_marking: true,
        country_of_origin: "DE".into(),
        svhc_substances: Some(vec![svhc()]),
        contains_battery: Some(false),
        repairability_info: Some("https://acme.example.com/toy-repair".into()),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Toy,
        ProductGroupData::Toy(toy_data()),
        "1.0.0",
        "ToyProductData",
    )
}
