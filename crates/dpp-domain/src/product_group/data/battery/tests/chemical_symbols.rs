//! A list of chemical symbols holds each symbol once, on construction and on read.

use serde_json::json;

use super::super::*;

#[test]
fn a_battery_over_both_thresholds_states_both_symbols() {
    let both = ChemicalSymbols::new(vec![HazardSymbol::Lead, HazardSymbol::Cadmium])
        .expect("two different symbols");
    assert_eq!(
        both.as_slice(),
        [HazardSymbol::Lead, HazardSymbol::Cadmium].as_slice()
    );
    assert_eq!(
        serde_json::to_value(&both).expect("serialises"),
        json!(["lead", "cadmium"])
    );
}

#[test]
fn a_repeated_symbol_is_refused() {
    for symbols in [
        vec![HazardSymbol::Cadmium, HazardSymbol::Cadmium],
        vec![
            HazardSymbol::Lead,
            HazardSymbol::Cadmium,
            HazardSymbol::Lead,
        ],
    ] {
        let repeated = symbols[symbols.len() - 1];
        let refusal = ChemicalSymbols::new(symbols).expect_err("a symbol repeats");
        assert_eq!(refusal, ChemicalSymbolsError::Repeated(repeated));
    }
}

#[test]
fn reading_refuses_what_construction_refuses_and_nothing_else() {
    assert!(serde_json::from_value::<ChemicalSymbols>(json!(["cadmium", "cadmium"])).is_err());
    assert!(serde_json::from_value::<ChemicalSymbols>(json!(["cadmium", "mercury"])).is_err());
    assert!(serde_json::from_value::<ChemicalSymbols>(json!(["cadmium", "lead"])).is_ok());
    assert!(serde_json::from_value::<ChemicalSymbols>(json!([])).is_ok());
}
