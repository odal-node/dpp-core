//! Which metals a chemistry contains, and shares declared for one it does not contain.

use super::super::*;

#[test]
fn lfp_regulates_lithium_only() {
    let m = chemistry_regulated_metals(&["LFP"]);
    assert!(m.lithium);
    assert!(!m.cobalt && !m.nickel && !m.lead);
    // case-insensitive
    assert_eq!(chemistry_regulated_metals(&["lfp"]), m);
}

#[test]
fn nmc_and_nca_regulate_cobalt_lithium_nickel() {
    for chem in ["NMC", "NCA"] {
        let m = chemistry_regulated_metals(&[chem]);
        assert!(m.cobalt && m.lithium && m.nickel);
        assert!(!m.lead);
    }
}

#[test]
fn lead_acid_regulates_lead_only() {
    let m = chemistry_regulated_metals(&["lead-acid"]);
    assert!(m.lead);
    assert!(!m.cobalt && !m.lithium && !m.nickel);
}

#[test]
fn unknown_chemistry_checks_all_metals() {
    let m = chemistry_regulated_metals(&["mystery-cell"]);
    assert!(m.cobalt && m.lithium && m.nickel && m.lead);
}

/// Cobalt is usual in both nickel chemistries, which a check may ask about, and not certain,
/// which a verdict has to be.
#[test]
fn a_metal_a_chemistry_may_hold_is_not_one_it_holds() {
    for nickel_based in ["NiMH", "nicd"] {
        let certain = known_chemistry_metals(&[nickel_based]).expect("known by name");
        assert!(certain.nickel && !certain.cobalt && !certain.lithium && !certain.lead);
        let possible = chemistry_regulated_metals(&[nickel_based]);
        assert_eq!(
            possible,
            RegulatedMetals {
                cobalt: true,
                ..certain
            }
        );
    }
}

/// The two agree on the other chemistries that are known, and only one of them admits to
/// the rest.
#[test]
fn a_chemistry_that_is_not_known_by_name_is_told_apart() {
    for known in ["LFP", " nmc ", "NCA", "LCO", "lead-acid"] {
        assert_eq!(
            known_chemistry_metals(&[known]),
            Some(chemistry_regulated_metals(&[known])),
            "{known}"
        );
    }
    for unknown in ["LiFePO4", "NMC811", "Li-ion", "solid-state", ""] {
        assert_eq!(known_chemistry_metals(&[unknown]), None, "{unknown}");
    }
}

/// A solid-state cell can have an NMC cathode, and both nickel chemistries hold cobalt, so
/// a share declared for one of these metals is no contradiction.
#[test]
fn a_metal_the_chemistry_may_hold_is_no_conflict() {
    let conflicts = recycled_content_chemistry_conflicts;
    assert!(conflicts(&["solid-state"], Some(16.0), Some(6.0), Some(6.0), None).is_empty());
    for nickel_based in ["NiMH", "NiCd"] {
        assert!(conflicts(&[nickel_based], Some(16.0), None, Some(6.0), None).is_empty());
        assert_eq!(
            conflicts(&[nickel_based], None, Some(6.0), None, Some(85.0)),
            ["lithium", "lead"]
        );
    }
}

#[test]
fn positive_cobalt_on_lfp_is_a_conflict() {
    let c = recycled_content_chemistry_conflicts(&["LFP"], Some(5.0), Some(12.0), None, None);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0], "cobalt");
}

#[test]
fn zero_cobalt_on_lfp_is_not_a_conflict() {
    // 0.0 declares "no recycled cobalt" — trivially true for an absent metal.
    let c = recycled_content_chemistry_conflicts(&["LFP"], Some(0.0), Some(12.0), Some(0.0), None);
    assert!(c.is_empty(), "got: {c:?}");
}

#[test]
fn nmc_cobalt_and_nickel_declared_no_conflict() {
    let c = recycled_content_chemistry_conflicts(&["NMC"], Some(16.0), Some(6.0), Some(8.0), None);
    assert!(c.is_empty(), "got: {c:?}");
}

#[test]
fn lead_declared_on_lfp_is_a_conflict() {
    let c = recycled_content_chemistry_conflicts(&["LFP"], None, Some(12.0), None, Some(80.0));
    assert_eq!(c.len(), 1);
    assert_eq!(c[0], "lead");
}

#[test]
fn unknown_chemistry_never_conflicts() {
    let c = recycled_content_chemistry_conflicts(
        &["mystery"],
        Some(5.0),
        Some(5.0),
        Some(5.0),
        Some(5.0),
    );
    assert!(c.is_empty());
}

/// The code and the word earlier schema versions had name the same chemistry, in any letter case.
#[test]
fn a_code_and_its_earlier_word_answer_alike() {
    for listed in crate::batteries::chemistry::LISTED_CHEMISTRIES {
        let by_code = known_chemistry_metals(&[listed.code]);
        assert!(by_code.is_some(), "{} has no metals here", listed.code);
        if let Some(word) = listed.earlier_word {
            assert_eq!(known_chemistry_metals(&[word]), by_code, "{word}");
            assert_eq!(
                chemistry_regulated_metals(&[word]),
                chemistry_regulated_metals(&[listed.code]),
                "{word}"
            );
        }
    }
}

/// Cells sold as LMO are often blended with NMC, and a sodium-ion positive electrode can be a
/// layered oxide with nickel. Neither is certain, so neither supports a verdict.
#[test]
fn a_blend_or_an_open_electrode_leaves_nickel_and_cobalt_possible() {
    for (chemistry, lithium) in [
        ("lithiumIonLMO", true),
        ("lithiumMetal", true),
        ("sodiumIon", false),
    ] {
        let certain = RegulatedMetals {
            cobalt: false,
            lithium,
            nickel: false,
            lead: false,
        };
        assert_eq!(known_chemistry_metals(&[chemistry]), Some(certain));
        assert_eq!(
            chemistry_regulated_metals(&[chemistry]),
            RegulatedMetals {
                cobalt: true,
                nickel: true,
                ..certain
            }
        );
    }
    assert_eq!(
        recycled_content_chemistry_conflicts(&["sodiumIon"], None, Some(6.0), Some(6.0), None),
        ["lithium"]
    );
}

/// A pack that mixes two chemistries holds the metals of both.
#[test]
fn a_battery_of_two_chemistries_holds_the_metals_of_each() {
    let mixed = ["lithiumIonLFP", "lithiumIonNMC"];
    let metals = known_chemistry_metals(&mixed).expect("both are known");
    assert!(metals.cobalt && metals.lithium && metals.nickel && !metals.lead);
    assert_eq!(chemistry_regulated_metals(&mixed), metals);
    assert!(
        recycled_content_chemistry_conflicts(&mixed, Some(16.0), Some(6.0), Some(6.0), None)
            .is_empty()
    );
}

/// Beside an unknown one, what the known chemistry holds stays certain, and nothing is ruled out.
#[test]
fn an_unknown_chemistry_beside_a_known_one_leaves_everything_possible() {
    let mixed = ["lithiumIonLFP", "mystery"];
    let certain = known_chemistry_metals(&mixed).expect("one of them is known");
    assert!(certain.lithium && !certain.cobalt && !certain.nickel && !certain.lead);
    let possible = chemistry_regulated_metals(&mixed);
    assert!(possible.cobalt && possible.lithium && possible.nickel && possible.lead);
}

/// No chemistry stated says nothing about the metals.
#[test]
fn no_chemistry_rules_nothing_out() {
    assert_eq!(known_chemistry_metals(&[]), None);
    let possible = chemistry_regulated_metals(&[]);
    assert!(possible.cobalt && possible.lithium && possible.nickel && possible.lead);
}
