//! [`ChemicalSymbolsError`] and [`HistogramError`] — why a list of symbols or a histogram was refused.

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

/// Error from constructing a [`Histogram`](super::Histogram).
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum HistogramError {
    /// A histogram with no bin states nothing, and the schema's `minItems` refuses the same list.
    #[error("a histogram has at least one bin")]
    NoBins,
    /// A bin holds a negative value, which the schema's `minimum` refuses as well.
    #[error("bin {bin} holds a negative value")]
    NegativeBinValue {
        /// The position of the first bin at fault.
        bin: usize,
    },
    /// The histogram states a range unit other than the one the key it sits under fixes.
    #[error("the bounds of this histogram are stated in {expected:?}, and in no other unit")]
    RangeUnit {
        /// The one range unit the key allows.
        expected: super::bin_units::HistogramRangeUnit,
    },
    /// A bound or a value is not a finite number. JSON has no such number, so a document
    /// cannot carry one.
    #[error("bin {bin} holds a figure that is not a finite number")]
    NotFinite {
        /// The position of the first bin at fault.
        bin: usize,
    },
}
