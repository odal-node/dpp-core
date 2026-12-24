//! The fully populated sample of `tyre`.

use super::shared::gs1_identifier;
use crate::product_group::*;

pub(super) fn tyre() -> ProductGroupData {
    ProductGroupData::Tyre(TyreData {
        product_identifier: gs1_identifier(),
        tyre_class: "C1".into(),
        fuel_efficiency_class: "B".into(),
        wet_grip_class: "A".into(),
        external_rolling_noise_db: 68.0,
        noise_performance_class: Some("B".into()),
        rolling_resistance_n_per_kn: Some(7.2),
        recycled_rubber_pct: Some(12.0),
        co2e_per_tyre_kg: Some(4.5),
    })
}
