//! The critical raw material concepts, and the names that map to them.

use serde_json::{Value, json};

use super::common::{passport_with, with_field};
use crate::semantic::{AccessLevel, project_battery};

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";

/// The 34 concepts of the Commission's critical-raw-material vocabulary, each with
/// the notation the model states and its English preferred label. The archive the
/// vocabulary comes from is not committed, so the list is restated here.
const CRITICAL_RAW_MATERIAL_CONCEPTS: [(&str, &str); 34] = [
    ("antimony", "Antimony"),
    ("arsenic", "Arsenic"),
    ("bauxiteAluminaAluminium", "Bauxite/alumina/aluminium"),
    ("baryte", "Baryte"),
    ("beryllium", "Beryllium"),
    ("bismuth", "Bismuth"),
    ("boron", "Boron"),
    ("cobalt", "Cobalt"),
    ("cokingCoal", "Coking coal"),
    ("copper", "Copper"),
    ("feldspar", "Feldspar"),
    ("fluorspar", "Fluorspar"),
    ("gallium", "Gallium"),
    ("germanium", "Germanium"),
    ("hafnium", "Hafnium"),
    ("helium", "Helium"),
    ("heavyRareEarthElements", "Heavy rare earth elements"),
    ("lightRareEarthElements", "Light rare earth elements"),
    ("lithium", "Lithium"),
    ("magnesium", "Magnesium"),
    ("manganese", "Manganese"),
    ("graphite", "Graphite"),
    ("nickelBatteryGrade", "Nickel – battery grade"),
    ("niobium", "Niobium"),
    ("phosphateRock", "Phosphate rock"),
    ("phosphorus", "Phosphorus"),
    ("platinumGroupMetals", "Platinum group metals"),
    ("scandium", "Scandium"),
    ("siliconMetal", "Silicon metal"),
    ("strontium", "Strontium"),
    ("tantalum", "Tantalum"),
    ("titaniumMetal", "Titanium metal"),
    ("tungsten", "Tungsten"),
    ("vanadium", "Vanadium"),
];

#[test]
fn every_critical_raw_material_concept_can_be_produced() {
    for (notation, label) in CRITICAL_RAW_MATERIAL_CONCEPTS {
        let iri = crate::semantic::vocabulary::critical_raw_material(label)
            .unwrap_or_else(|e| panic!("`{label}` has no mapping to `{notation}`: {e}"));
        assert_eq!(iri, format!("{CORE}critical-raw-material#{notation}"));
    }
}

#[test]
fn a_critical_raw_material_is_projected_whatever_its_concept() {
    let names: Vec<Value> = CRITICAL_RAW_MATERIAL_CONCEPTS
        .iter()
        .map(|(_, label)| json!({ "name": label }))
        .collect();
    let data = with_field("ev", "criticalRawMaterials", Value::Array(names));
    let projection = project_battery(&passport_with(data)).expect("the battery projects");
    let emitted = projection.documents[&AccessLevel::Pub]["criticalRawMaterials"]
        .as_array()
        .expect("a list");
    assert_eq!(emitted.len(), CRITICAL_RAW_MATERIAL_CONCEPTS.len());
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
