//! The fully populated sample of `steel`.

use super::shared::gs1_identifier;
use crate::product_group::*;

pub(super) fn steel() -> ProductGroupData {
    ProductGroupData::Steel(SteelData {
        product_identifier: gs1_identifier(),
        co2e_per_tonne_steel: 1.8,
        recycled_scrap_content_pct: 35.0,
        product_category: "flat".into(),
        country_of_origin: "DE".into(),
        production_route: SteelProductionRoute::ElectricArc,
        annual_production_tonnes: Some(250_000.0),
    })
}
