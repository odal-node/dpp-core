//! The `electronics` case.

use chrono::{DateTime, Utc};
use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::{
    DeviceType, ElectronicsData, EnergyEfficiencyClass, Gtin, ProductGroup, ProductGroupData,
    RepairabilityScore,
};

use super::shared::{Case, VALID_GTIN, crm, svhc};

pub(crate) fn electronics_data() -> ElectronicsData {
    ElectronicsData {
        repairability_index_inputs: None,
        index_scope_exclusion: None,
        product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
        product_category: DeviceType::Smartphone,
        energy_efficiency_class: EnergyEfficiencyClass::B,
        co2e_per_unit_kg: 210.0,
        repairability_score: Some(RepairabilityScore::from_scalar(7.5)),
        spare_parts_available: Some(true),
        repair_manual_url: Some("https://acme.example.com/repair".into()),
        disassembly_instructions_url: Some("https://acme.example.com/disassembly".into()),
        svhc_substances: Some(vec![svhc()]),
        rohs_compliant: Some(true),
        critical_raw_materials: Some(vec![crm()]),
        recycled_content_pct: Some(35.0),
        standby_power_w: Some(0.4),
        expected_lifetime_years: Some(7),
        // Fixed rather than `Utc::now()`: this value reaches the committed
        // Environment fixtures, and a clock reading there would make them differ
        // on every run.
        firmware_update_until: Some(
            "2031-06-30T00:00:00Z"
                .parse::<DateTime<Utc>>()
                .expect("a date"),
        ),
    }
}

pub(super) fn case() -> Case {
    (
        ProductGroup::Electronics,
        ProductGroupData::Electronics(electronics_data()),
        "1.0.0",
        "ElectronicsProductData",
    )
}
