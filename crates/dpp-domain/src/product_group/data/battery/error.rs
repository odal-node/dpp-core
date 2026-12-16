//! [`ChemicalSymbolsError`] — why a list of chemical symbols was refused.

use super::hazardous_substance::HazardSymbol;

/// Error from constructing a [`ChemicalSymbols`](super::ChemicalSymbols).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum ChemicalSymbolsError {
    /// A symbol is stated more than once. A battery is marked with each Art. 13(5)
    /// symbol at most once, and the schema's `uniqueItems` refuses the same list.
    #[error("chemical symbol {0:?} is stated more than once")]
    Repeated(HazardSymbol),
}
