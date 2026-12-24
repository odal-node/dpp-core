//! The `construction` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{ConstructionData, Gtin, ProductGroup, ProductGroupData};

use super::shared::{Case, VALID_GTIN};

fn construction_data() -> ConstructionData {
    ConstructionData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        product_family: "cement".into(),
        country_of_origin: "DE".into(),
        co2e_per_functional_unit_kg: 0.6,
        functional_unit: "per tonne".into(),
        recycled_content_pct: Some(25.0),
        epd_url: Some("https://acme.example.com/epd".into()),
        ce_marking: Some(true),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Construction,
        ProductGroupData::Construction(construction_data()),
        "1.0.0",
        "ConstructionProductData",
    )
}
