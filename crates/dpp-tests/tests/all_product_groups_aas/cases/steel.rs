//! The `steel` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{Gtin, ProductGroup, ProductGroupData, SteelData, SteelProductionRoute};

use super::shared::{Case, VALID_GTIN};

fn steel_data() -> SteelData {
    SteelData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        co2e_per_tonne_steel: 1.8,
        recycled_scrap_content_pct: 85.0,
        product_category: "flat".into(),
        country_of_origin: "SE".into(),
        production_route: SteelProductionRoute::ElectricArc,
        annual_production_tonnes: Some(120000.0),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Steel,
        ProductGroupData::Steel(steel_data()),
        "1.0.0",
        "SteelProductData",
    )
}
