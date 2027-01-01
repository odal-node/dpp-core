//! The chemistries on the European Commission's list, and the other words they go by.

/// One chemistry of the Commission's battery-chemistry list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedChemistry {
    /// The Commission's code, which a passport states from schema v3.0.0 on.
    pub code: &'static str,
    /// The word the schema versions before v3.0.0 had for it, where they had one.
    pub earlier_word: Option<&'static str>,
    /// Other ways to write it. None of them is read as this chemistry. They are here to ask an
    /// author who wrote one whether the code was meant.
    pub also_written: &'static [&'static str],
}

/// The list of release 2.0.0 of the *DPP Registry – Semantic Data Artifacts* (17 December 2026),
/// `battery-chemistry.ttl`, in its order and without `otherChemistry`, which stands for every
/// chemistry that is not here.
///
/// A list that stored passports are read against only grows. A code the Commission takes out stays
/// here, because a signed passport that states it cannot be rewritten.
pub const LISTED_CHEMISTRIES: &[ListedChemistry] = &[
    ListedChemistry {
        code: "leadAcid",
        earlier_word: Some("lead-acid"),
        also_written: &["Pb"],
    },
    ListedChemistry {
        code: "nickelCadmium",
        earlier_word: Some("NiCd"),
        also_written: &["Ni-Cd", "nickel-cadmium"],
    },
    ListedChemistry {
        code: "nickelMetalHydride",
        earlier_word: Some("NiMH"),
        also_written: &["Ni-MH", "nickel-metal hydride"],
    },
    ListedChemistry {
        code: "lithiumIonNMC",
        earlier_word: Some("NMC"),
        also_written: &[
            "NCM",
            "Li-ion NMC",
            "lithium-ion NMC",
            "lithium nickel manganese cobalt oxide",
        ],
    },
    ListedChemistry {
        code: "lithiumIonLFP",
        earlier_word: Some("LFP"),
        also_written: &[
            "LiFePO4",
            "Li-ion LFP",
            "lithium-ion LFP",
            "lithium iron phosphate",
        ],
    },
    ListedChemistry {
        code: "lithiumIonLMO",
        earlier_word: None,
        also_written: &[
            "LMO",
            "LiMn2O4",
            "Li-ion LMO",
            "lithium-ion LMO",
            "lithium manganese oxide",
        ],
    },
    ListedChemistry {
        code: "lithiumIonLCO",
        earlier_word: Some("LCO"),
        also_written: &[
            "LiCoO2",
            "Li-ion LCO",
            "lithium-ion LCO",
            "lithium cobalt oxide",
        ],
    },
    ListedChemistry {
        code: "lithiumIonNCA",
        earlier_word: Some("NCA"),
        also_written: &[
            "Li-ion NCA",
            "lithium-ion NCA",
            "lithium nickel cobalt aluminium oxide",
        ],
    },
    ListedChemistry {
        code: "lithiumMetal",
        earlier_word: None,
        also_written: &["Li-metal"],
    },
    ListedChemistry {
        code: "sodiumIon",
        earlier_word: None,
        also_written: &["Na-ion"],
    },
];

/// The listed chemistry that `name` is the code or the earlier word of, whatever the letter case.
///
/// A chemistry is free text beside the list, so `None` says that the name is not on it and not
/// that there is no such chemistry.
#[must_use]
pub fn listed_chemistry(name: &str) -> Option<&'static ListedChemistry> {
    let name = name.trim();
    LISTED_CHEMISTRIES.iter().find(|listed| {
        listed.code.eq_ignore_ascii_case(name)
            || listed
                .earlier_word
                .is_some_and(|word| word.eq_ignore_ascii_case(name))
    })
}

/// Whether `name` is the code of a listed chemistry, whatever the letter case, and not the earlier
/// word for it.
///
/// The schema versions before v3.0.0 had words and no codes. A code in the text of such a passport
/// is free text like any other, and which metals that battery contains is not known.
#[must_use]
pub fn is_chemistry_code(name: &str) -> bool {
    listed_chemistry(name).is_some_and(|listed| listed.code.eq_ignore_ascii_case(name.trim()))
}

/// The listed chemistry that `name` may be another way to write, for a question to its author.
///
/// Letter case, spaces and hyphens do not count, so `lithium ion (LFP)` is not found and
/// `Lithium Iron Phosphate` is. A name [`listed_chemistry`] knows is not in question.
#[must_use]
pub fn chemistry_perhaps_meant(name: &str) -> Option<&'static ListedChemistry> {
    if listed_chemistry(name).is_some() {
        return None;
    }
    LISTED_CHEMISTRIES.iter().find(|listed| {
        core::iter::once(&listed.code)
            .chain(listed.earlier_word.iter())
            .chain(listed.also_written)
            .any(|written| same_letters(written, name))
    })
}

/// Whether two names have the same letters and digits, apart from their case.
fn same_letters(a: &str, b: &str) -> bool {
    let letters = |name| {
        str::chars(name)
            .filter(|c| !matches!(c, ' ' | '-'))
            .map(|c| c.to_ascii_lowercase())
    };
    letters(a).eq(letters(b))
}
