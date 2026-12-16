//! What a battery record carrying the keys of v2.12.0, or only those before it, reads
//! and writes.

use super::super::*;
use serde_json::{Value, json};

fn read(value: Value) -> BatteryData {
    serde_json::from_value(value).expect("the battery reads")
}

fn base() -> Value {
    serde_json::to_value(crate::test_support::sample_battery_data()).expect("serialises")
}

fn with(fields: Value) -> Value {
    let mut value = base();
    for (key, member) in fields.as_object().expect("an object") {
        value[key] = member.clone();
    }
    value
}

/// A record written before v2.12.0 keeps every legacy key under its own name, and writes
/// back the same document: no legacy value is moved into a successor.
#[test]
fn a_record_with_only_the_legacy_keys_reads_and_writes_back_unchanged() {
    let stored = with(json!({
        "euDeclarationOfConformity": "https://example.invalid/declaration",
        "disassemblyInstructionsUrl": "https://example.invalid/dismantling",
        "wasteBatteryInformation": "Return to a collection point.",
        "hazardSymbol": "cadmium"
    }));
    let battery = read(stored.clone());
    assert_eq!(
        battery.eu_declaration_of_conformity.as_deref(),
        Some("https://example.invalid/declaration")
    );
    assert_eq!(
        battery.waste_battery_information.as_deref(),
        Some("Return to a collection point.")
    );
    assert_eq!(battery.hazard_symbol, Some(HazardSymbol::Cadmium));
    assert!(battery.eu_declaration_of_conformity_document.is_none());
    assert!(battery.dismantling_information_document.is_none());
    // The single text is not one of the ten items.
    assert!(battery.waste_battery_management.is_none());
    assert!(battery.chemical_symbols.is_none());
    assert_eq!(serde_json::to_value(&battery).expect("serialises"), stored);
}

#[test]
fn the_new_keys_round_trip_beside_the_legacy_ones() {
    let stored = with(json!({
        "hazardSymbol": "lead",
        "euDeclarationOfConformity": "https://example.invalid/old",
        "euDeclarationOfConformityDocument": {
            "url": "https://example.invalid/declaration.pdf",
            "mediaType": "application/pdf",
            "title": "Declaration"
        },
        "sparePartsDocument": { "url": "https://example.invalid/s", "mediaType": "text/html" },
        "wasteBatteryManagement": {
            "endUserRoleInWastePrevention": "Avoid damage.",
            "batterySubstancesImpact": "Lithium harms waters."
        },
        "chemicalSymbols": ["cadmium", "lead"],
        "detailedComposition": "Cathode LiFePO4"
    }));
    let battery = read(stored.clone());
    assert_eq!(
        battery
            .chemical_symbols
            .as_ref()
            .map(ChemicalSymbols::as_slice),
        Some([HazardSymbol::Cadmium, HazardSymbol::Lead].as_slice())
    );
    assert_eq!(battery.hazard_symbol, Some(HazardSymbol::Lead));
    let document = battery
        .eu_declaration_of_conformity_document
        .as_ref()
        .expect("the typed reference");
    assert_eq!(document.media_type(), "application/pdf");
    let waste = battery
        .waste_battery_management
        .as_ref()
        .expect("the items");
    assert_eq!(
        waste.end_user_role_in_waste_prevention.as_deref(),
        Some("Avoid damage.")
    );
    assert!(waste.separate_collection_points.is_none());
    assert_eq!(serde_json::to_value(&battery).expect("serialises"), stored);
}

/// A reference that could not have been built cannot be read, inside a battery too.
#[test]
fn a_malformed_document_reference_refuses_the_battery() {
    for bad in [
        json!({ "url": "https://example.invalid/d", "mediaType": "pdf" }),
        json!({ "url": "d.pdf", "mediaType": "application/pdf" }),
        json!({ "mediaType": "application/pdf" }),
    ] {
        let value = with(json!({ "testReportDocument": bad }));
        assert!(serde_json::from_value::<BatteryData>(value).is_err());
    }
}

/// The waste items are named as the regulation lists them, and an unknown one is kept
/// out by the schema, not silently renamed here.
#[test]
fn the_waste_block_is_ten_named_text_members() {
    let all = crate::test_support::sample_waste_battery_management();
    let value = serde_json::to_value(&all).expect("serialises");
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "batteryLabelSymbolMeaning",
            "batterySubstancesImpact",
            "endUserRoleInSeparateCollection",
            "endUserRoleInWastePrevention",
            "preparationForRepurposingFacilities",
            "preparationForReuseFacilities",
            "separateCollectionPoints",
            "takeBackCollectionPoints",
            "wasteBatterySafetyInstructions",
            "wasteBatteryTreatmentFacilities",
        ]
    );
}
