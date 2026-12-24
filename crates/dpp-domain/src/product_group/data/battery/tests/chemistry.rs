//! Chemistry parsing and round-trips.

use super::super::*;

/// The code is matched exactly, and any other text is kept as it was declared.
#[test]
fn a_chemistry_with_no_code_keeps_its_text() {
    for declared in ["Na-ion", "lfp", "Other", ""] {
        let read: BatteryChemistry = serde_json::from_value(declared.into()).unwrap();
        assert_eq!(read, BatteryChemistry::Other(declared.to_owned()));
        assert_eq!(serde_json::to_value(&read).unwrap(), declared);
    }
    let read: BatteryChemistry = serde_json::from_value("NiMH".into()).unwrap();
    assert_eq!(read, BatteryChemistry::NiMh);
    assert!(serde_json::from_value::<BatteryChemistry>(1.into()).is_err());
}

#[test]
fn battery_chemistry_wire_str_matches_serde_serialization() {
    for chem in [
        BatteryChemistry::Lfp,
        BatteryChemistry::Nmc,
        BatteryChemistry::Nca,
        BatteryChemistry::Lco,
        BatteryChemistry::NiMh,
        BatteryChemistry::NiCd,
        BatteryChemistry::LeadAcid,
        BatteryChemistry::SolidState,
        BatteryChemistry::Other("Na-ion".to_owned()),
    ] {
        let serialized = serde_json::to_value(&chem).unwrap();
        assert_eq!(
            serialized.as_str().unwrap(),
            chem.wire_str(),
            "wire_str() disagrees with serde for {chem:?}"
        );
    }
}
