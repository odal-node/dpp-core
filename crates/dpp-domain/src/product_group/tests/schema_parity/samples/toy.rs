//! The fully populated sample of `toy`.

use super::shared::{gs1_identifier, svhc};
use crate::product_group::*;

pub(super) fn toy() -> ProductGroupData {
    ProductGroupData::Toy(ToyData {
        product_identifier: gs1_identifier(),
        age_group: "3-6".into(),
        primary_material: "wood".into(),
        ce_marking: true,
        country_of_origin: "DE".into(),
        svhc_substances: Some(vec![svhc()]),
        contains_battery: Some(true),
        repairability_info: Some("Replaceable sound module".into()),
    })
}
