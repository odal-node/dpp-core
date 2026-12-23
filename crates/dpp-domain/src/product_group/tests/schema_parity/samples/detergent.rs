//! The fully populated sample of `detergent`.

use super::shared::gs1_identifier;
use crate::product_group::*;

pub(super) fn detergent() -> ProductGroupData {
    ProductGroupData::Detergent(DetergentData {
        product_identifier: gs1_identifier(),
        product_type: "laundry".into(),
        format: "liquid".into(),
        surfactants: vec![SurfactantEntry {
            name: "Sodium Laureth Sulfate".into(),
            biodegradable: true,
            concentration_band: "5-15%".into(),
            cas_number: Some("3088-31-1".into()),
        }],
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(0.4),
        packaging_recyclable: Some(true),
        recommended_dosage_ml: Some(60.0),
        biodegradable: Some(true),
    })
}
