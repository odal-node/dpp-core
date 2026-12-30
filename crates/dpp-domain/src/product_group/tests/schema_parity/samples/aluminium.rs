//! The fully populated sample of `aluminium`.

use super::shared::gs1_identifier;
use crate::product_group::*;

pub(super) fn aluminium() -> ProductGroupData {
    ProductGroupData::Aluminium(AluminiumData {
        product_identifier: gs1_identifier(),
        alloy_grade: "6xxx".into(),
        production_route: AluminiumProductionRoute::SecondaryRecycled,
        co2e_per_tonne_kg: 1200.0,
        recycled_content_pct: 60.0,
        country_of_origin: "DE".into(),
        annual_production_tonnes: Some(12_000.0),
    })
}
