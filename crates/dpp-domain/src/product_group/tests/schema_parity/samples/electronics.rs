//! The fully populated sample of `electronics`.

use super::shared::{at, critical_raw_material, gs1_identifier, svhc};
use crate::product_group::data::electronics::{
    IndexScopeExclusion, PriorityPartScores, RepairabilityIndexDeclaration,
};
use crate::product_group::*;

fn part_scores() -> PriorityPartScores {
    PriorityPartScores {
        battery: 5,
        display_assembly: 5,
        back_cover: 5,
        front_camera: 5,
        rear_camera: 5,
        charging_port: 5,
        mechanical_button: 5,
        microphone: 5,
        speaker: 5,
        folding_mechanism: Some(5),
    }
}

pub(super) fn electronics() -> ProductGroupData {
    ProductGroupData::Electronics(ElectronicsData {
        product_identifier: gs1_identifier(),
        product_category: DeviceType::Smartphone,
        energy_efficiency_class: EnergyEfficiencyClass::B,
        co2e_per_unit_kg: 120.0,
        repairability_score: Some(RepairabilityScore {
            overall: 7.5,
            criteria: vec![
                RepairCriterion {
                    name: "spare-parts-availability".into(),
                    score: 8.0,
                    weight: 0.5,
                },
                RepairCriterion {
                    name: "disassembly".into(),
                    score: 7.0,
                    weight: 0.5,
                },
            ],
        }),
        repairability_index_inputs: Some(RepairabilityIndexDeclaration {
            disassembly_depth: part_scores(),
            fasteners: part_scores(),
            tools: part_scores(),
            spare_parts: 4,
            software_updates: 3,
            repair_information: 2,
        }),
        index_scope_exclusion: Some(IndexScopeExclusion::RollableDisplay),
        spare_parts_available: Some(true),
        repair_manual_url: Some("https://example.com/repair".into()),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        svhc_substances: Some(vec![svhc()]),
        rohs_compliant: Some(true),
        critical_raw_materials: Some(vec![critical_raw_material()]),
        recycled_content_pct: Some(30.0),
        standby_power_w: Some(0.5),
        expected_lifetime_years: Some(5),
        firmware_update_until: Some(at()),
    })
}
