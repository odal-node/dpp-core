//! The fully populated sample of `construction`.

use super::shared::gs1_identifier;
use crate::product_group::*;

pub(super) fn construction() -> ProductGroupData {
    ProductGroupData::Construction(ConstructionData {
        product_identifier: gs1_identifier(),
        product_family: "cement".into(),
        country_of_origin: "DE".into(),
        co2e_per_functional_unit_kg: 0.8,
        functional_unit: "per tonne".into(),
        recycled_content_pct: Some(5.0),
        epd_url: Some("https://example.com/epd".into()),
        ce_marking: Some(true),
    })
}
