//! The `aluminium` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{AluminiumData, AluminiumProductionRoute, Gtin, ProductGroup, ProductGroupData};

use super::shared::{Case, VALID_GTIN};

fn aluminium_data() -> AluminiumData {
    AluminiumData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        alloy_grade: "6xxx".into(),
        production_route: AluminiumProductionRoute::SecondaryRecycled,
        co2e_per_tonne_kg: 4000.0,
        recycled_content_pct: 75.0,
        country_of_origin: "NO".into(),
        annual_production_tonnes: Some(50000.0),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Aluminium,
        ProductGroupData::Aluminium(aluminium_data()),
        "1.0.0",
        "AluminiumProductData",
    )
}
