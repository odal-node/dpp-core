//! The critical raw material concepts, and the names that map to them.

use serde_json::{Value, json};

use dpp_rules::batteries::critical_raw_material::CRITICAL_RAW_MATERIALS;

use super::common::{passport_with, with_field};
use crate::semantic::{AccessLevel, project_battery};

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";

#[test]
fn every_critical_raw_material_concept_can_be_produced() {
    for material in CRITICAL_RAW_MATERIALS {
        for written in [material.code, material.name] {
            let iri = crate::semantic::vocabulary::critical_raw_material(written)
                .unwrap_or_else(|e| panic!("`{written}`: {e}"));
            assert_eq!(
                iri,
                format!("{CORE}critical-raw-material#{}", material.code)
            );
        }
    }
}

#[test]
fn a_critical_raw_material_is_projected_whatever_its_concept() {
    let names: Vec<Value> = CRITICAL_RAW_MATERIALS
        .iter()
        .map(|material| json!({ "name": material.code }))
        .collect();
    let data = with_field("ev", "criticalRawMaterials", Value::Array(names));
    let projection = project_battery(&passport_with(data)).expect("the battery projects");
    let emitted = projection.documents[&AccessLevel::Pub]["criticalRawMaterials"]
        .as_array()
        .expect("a list");
    assert_eq!(emitted.len(), CRITICAL_RAW_MATERIALS.len());
}

#[test]
fn spelling_variants_of_a_critical_raw_material_map_to_its_concept() {
    for (name, notation) in [
        ("Barite", "baryte"),
        ("Platinum-group metals", "platinumGroupMetals"),
        ("Nickel - battery grade", "nickelBatteryGrade"),
        ("Battery-grade nickel", "nickelBatteryGrade"),
    ] {
        let iri = crate::semantic::vocabulary::critical_raw_material(name)
            .unwrap_or_else(|e| panic!("`{name}`: {e}"));
        assert_eq!(iri, format!("{CORE}critical-raw-material#{notation}"));
    }
}
