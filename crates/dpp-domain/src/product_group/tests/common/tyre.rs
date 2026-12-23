//! A schema-valid instance of `tyre`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn sample_tyre_data() -> ProductGroupData {
    ProductGroupData::Tyre(TyreData {
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").unwrap(),
        ),
        tyre_class: "C1".into(),
        fuel_efficiency_class: "B".into(),
        wet_grip_class: "A".into(),
        external_rolling_noise_db: 68.0,
        noise_performance_class: None,
        rolling_resistance_n_per_kn: None,
        recycled_rubber_pct: None,
        co2e_per_tyre_kg: None,
    })
}
