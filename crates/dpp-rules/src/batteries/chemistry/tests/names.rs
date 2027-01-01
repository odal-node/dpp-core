//! The names a listed chemistry goes by.

use super::super::*;

#[test]
fn a_code_and_an_earlier_word_name_a_listed_chemistry_in_any_letter_case() {
    for name in ["lithiumIonLFP", "LITHIUMIONLFP", "LFP", " lfp "] {
        let listed = listed_chemistry(name).unwrap_or_else(|| panic!("{name} is listed"));
        assert_eq!(listed.code, "lithiumIonLFP");
    }
    assert_eq!(
        listed_chemistry("lead-acid").map(|l| l.code),
        Some("leadAcid")
    );
    // Another way to write one is not the name of it.
    for name in ["LiFePO4", "Na-ion", "LMO", "solid-state", ""] {
        assert_eq!(listed_chemistry(name), None, "{name}");
    }
}

#[test]
fn a_code_is_told_from_the_earlier_word() {
    for name in ["lithiumIonLFP", "lithiumionlfp", " leadAcid "] {
        assert!(is_chemistry_code(name), "{name}");
    }
    for name in ["LFP", "lead-acid", "LiFePO4", "solid-state", ""] {
        assert!(!is_chemistry_code(name), "{name}");
    }
}

#[test]
fn another_way_to_write_one_is_a_question_and_a_known_name_is_not() {
    for (name, code) in [
        ("Lithium Iron Phosphate", "lithiumIonLFP"),
        ("lifepo4", "lithiumIonLFP"),
        ("Li-ion NMC", "lithiumIonNMC"),
        ("Ni-MH", "nickelMetalHydride"),
        ("Na-ion", "sodiumIon"),
        ("sodium-ion", "sodiumIon"),
        ("lead acid", "leadAcid"),
        ("pb", "leadAcid"),
    ] {
        assert_eq!(chemistry_perhaps_meant(name).map(|l| l.code), Some(code));
    }
    for name in ["lithiumIonLFP", "lfp", "solid-state", "NMC811", ""] {
        assert_eq!(chemistry_perhaps_meant(name), None, "{name}");
    }
}

/// Two chemistries that share a way to be written would make a question name the wrong one.
#[test]
fn no_two_listed_chemistries_share_a_name() {
    for listed in LISTED_CHEMISTRIES {
        let names = [listed.code]
            .into_iter()
            .chain(listed.earlier_word)
            .chain(listed.also_written.iter().copied());
        for name in names {
            let found = listed_chemistry(name).or_else(|| chemistry_perhaps_meant(name));
            assert_eq!(found, Some(listed), "{name}");
        }
    }
}
