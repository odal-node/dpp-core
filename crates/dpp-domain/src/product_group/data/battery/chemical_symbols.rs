//! [`ChemicalSymbols`] — every Art. 13(5) symbol a battery is marked with.

use serde::{Deserialize, Serialize};

use super::as_written::AsWritten;
use super::error::ChemicalSymbolsError;
use super::hazardous_substance::HazardSymbol;

/// The Art. 13(5) chemical symbols a battery is marked with, each at most once —
/// **Annex XIII point 1(q)**.
///
/// A battery over both the cadmium and the lead threshold carries both symbols, so the
/// list can hold two. It never holds one twice: the schema declares `uniqueItems`, and
/// this type refuses a repeat on construction and on read, so the two agree on what a
/// valid list is. Order is kept as given.
///
/// An empty list is accepted and states nothing: a battery that carries no symbol leaves
/// the key out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "Vec<AsWritten<HazardSymbol>>",
    into = "Vec<AsWritten<HazardSymbol>>"
)]
pub struct ChemicalSymbols(Vec<AsWritten<HazardSymbol>>);

impl ChemicalSymbols {
    /// Build the list, refusing a symbol stated twice.
    ///
    /// # Errors
    ///
    /// [`ChemicalSymbolsError::Repeated`], naming the first symbol that repeats.
    pub fn new(symbols: Vec<HazardSymbol>) -> Result<Self, ChemicalSymbolsError> {
        symbols
            .into_iter()
            .map(AsWritten::from)
            .collect::<Vec<_>>()
            .try_into()
    }

    /// The symbols, in the order they were given.
    #[must_use]
    pub fn as_slice(&self) -> &[AsWritten<HazardSymbol>] {
        &self.0
    }
}

impl TryFrom<Vec<AsWritten<HazardSymbol>>> for ChemicalSymbols {
    type Error = ChemicalSymbolsError;

    fn try_from(symbols: Vec<AsWritten<HazardSymbol>>) -> Result<Self, Self::Error> {
        for (at, symbol) in symbols.iter().enumerate() {
            let symbol = symbol.value();
            if symbols[..at].iter().any(|before| before.value() == symbol) {
                return Err(ChemicalSymbolsError::Repeated(symbol));
            }
        }
        Ok(Self(symbols))
    }
}

impl From<ChemicalSymbols> for Vec<AsWritten<HazardSymbol>> {
    fn from(symbols: ChemicalSymbols) -> Self {
        symbols.0
    }
}
