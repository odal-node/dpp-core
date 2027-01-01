//! [`BatteryChemistry`] — one chemistry a battery states.

use serde::{Deserialize, Serialize};

/// One chemistry: one on the European Commission's battery-chemistry list, or
/// [`Other`](Self::Other) with the text as declared.
///
/// No act closes the list and new chemistries reach the market, so nothing is replaced:
/// `solid-state` is read, stored and signed as `solid-state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[non_exhaustive]
pub enum BatteryChemistry {
    LeadAcid,
    NiCd,
    NiMh,
    Nmc,
    Lfp,
    Lmo,
    Lco,
    Nca,
    LithiumMetal,
    SodiumIon,
    /// A chemistry that is not on the list, as it was declared.
    Other(String),
}

impl BatteryChemistry {
    /// The Commission's code, e.g. `"lithiumIonLFP"`, or the declared text of an
    /// [`Other`](Self::Other).
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::LeadAcid => "leadAcid",
            Self::NiCd => "nickelCadmium",
            Self::NiMh => "nickelMetalHydride",
            Self::Nmc => "lithiumIonNMC",
            Self::Lfp => "lithiumIonLFP",
            Self::Lmo => "lithiumIonLMO",
            Self::Lco => "lithiumIonLCO",
            Self::Nca => "lithiumIonNCA",
            Self::LithiumMetal => "lithiumMetal",
            Self::SodiumIon => "sodiumIon",
            Self::Other(declared) => declared,
        }
    }
}

/// A code is matched exactly, and any other text is kept as it was declared.
impl From<String> for BatteryChemistry {
    fn from(declared: String) -> Self {
        match declared.as_str() {
            "leadAcid" => Self::LeadAcid,
            "nickelCadmium" => Self::NiCd,
            "nickelMetalHydride" => Self::NiMh,
            "lithiumIonNMC" => Self::Nmc,
            "lithiumIonLFP" => Self::Lfp,
            "lithiumIonLMO" => Self::Lmo,
            "lithiumIonLCO" => Self::Lco,
            "lithiumIonNCA" => Self::Nca,
            "lithiumMetal" => Self::LithiumMetal,
            "sodiumIon" => Self::SodiumIon,
            _ => Self::Other(declared),
        }
    }
}

impl From<BatteryChemistry> for String {
    fn from(chemistry: BatteryChemistry) -> Self {
        match chemistry {
            BatteryChemistry::Other(declared) => declared,
            listed => listed.code().to_owned(),
        }
    }
}
