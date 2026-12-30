//! [`BatteryChemistry`] — the cell chemistry a battery declares.

use serde::{Deserialize, Serialize};

/// The chemistry a battery declares: one of the codes this build knows, or
/// [`Other`](Self::Other) with the text as declared.
///
/// The schema types it as free text, because no act closes the list and new chemistries
/// reach the market. So nothing is replaced: `Na-ion` is read, stored and signed as
/// `Na-ion`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum BatteryChemistry {
    #[serde(rename = "LFP")]
    Lfp,
    #[serde(rename = "NMC")]
    Nmc,
    #[serde(rename = "NCA")]
    Nca,
    #[serde(rename = "LCO")]
    Lco,
    #[serde(rename = "NiMH")]
    NiMh,
    #[serde(rename = "NiCd")]
    NiCd,
    #[serde(rename = "lead-acid")]
    LeadAcid,
    #[serde(rename = "solid-state")]
    SolidState,
    /// A chemistry this build has no code for, as it was declared.
    #[serde(untagged)]
    Other(String),
}

impl BatteryChemistry {
    /// The chemistry as it is written, e.g. `"LFP"`, `"lead-acid"`, or the declared text
    /// of an [`Other`](Self::Other).
    pub fn wire_str(&self) -> &str {
        match self {
            Self::Lfp => "LFP",
            Self::Nmc => "NMC",
            Self::Nca => "NCA",
            Self::Lco => "LCO",
            Self::NiMh => "NiMH",
            Self::NiCd => "NiCd",
            Self::LeadAcid => "lead-acid",
            Self::SolidState => "solid-state",
            Self::Other(declared) => declared,
        }
    }
}
