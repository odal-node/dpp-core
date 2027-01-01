//! The critical raw materials are found by code and by name, and by nothing that means another.

use crate::batteries::critical_raw_material::{CRITICAL_RAW_MATERIALS, critical_raw_material};

#[test]
fn every_material_is_found_by_its_code_its_name_and_its_other_spellings() {
    for material in CRITICAL_RAW_MATERIALS {
        for written in [material.code, material.name]
            .iter()
            .chain(material.also_written)
        {
            assert_eq!(critical_raw_material(written), Some(material), "{written}");
        }
    }
    let coal = critical_raw_material("  COKING COAL ").expect("case and blanks do not count");
    assert_eq!(coal.code, "cokingCoal");
}

#[test]
fn a_broader_name_is_not_taken_for_a_listed_material() {
    for name in [
        "nickel",
        "aluminium",
        "bauxite",
        "rare earth elements",
        "silicon",
        "titanium",
        "platinum",
        "none",
        "",
    ] {
        assert_eq!(critical_raw_material(name), None, "{name}");
    }
}
