//! The `detergent` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{DetergentData, Gtin, ProductGroup, ProductGroupData, SurfactantEntry};

use super::shared::{Case, VALID_GTIN};

fn detergent_data() -> DetergentData {
    DetergentData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        product_type: "laundry".into(),
        format: "liquid".into(),
        surfactants: vec![SurfactantEntry {
            name: "Sodium laureth sulfate".into(),
            biodegradable: true,
            concentration_band: "5-15%".into(),
            cas_number: Some("9004-82-4".into()),
        }],
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(1.2),
        packaging_recyclable: Some(true),
        recommended_dosage_ml: Some(35.0),
        biodegradable: Some(true),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Detergent,
        ProductGroupData::Detergent(detergent_data()),
        "1.0.0",
        "DetergentProductData",
    )
}
