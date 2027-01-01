//! A schema-valid instance of `battery`, built from its Rust type.

use crate::product_group::*;

pub(in crate::product_group::tests) fn minimal_battery_data() -> ProductGroupData {
    ProductGroupData::Battery(Box::new(BatteryData {
        due_diligence_url: Some("https://acme.example.com/due-diligence".into()),
        dismantling_information_document: Some(crate::test_support::sample_documents(
            "dismantling",
        )),
        ..crate::test_support::sample_battery_data()
    }))
}
