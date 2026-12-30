//! The `tyre` case.

use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{Gtin, ProductGroup, ProductGroupData, TyreData};

use super::shared::{Case, VALID_GTIN};

fn tyre_data() -> TyreData {
    TyreData {
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        tyre_class: "C1".into(),
        fuel_efficiency_class: "B".into(),
        wet_grip_class: "A".into(),
        external_rolling_noise_db: 70.0,
        noise_performance_class: Some("B".into()),
        rolling_resistance_n_per_kn: Some(6.5),
        recycled_rubber_pct: Some(18.0),
        co2e_per_tyre_kg: Some(85.0),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Tyre,
        ProductGroupData::Tyre(tyre_data()),
        "1.0.0",
        "TyreProductData",
    )
}
