//! [`Histogram`] and [`HistogramBin`] — a distribution recorded in bins its recorder chose.

use serde::{Deserialize, Serialize};

use super::as_written::AsWritten;
use super::bin_units::{HistogramRangeUnit, HistogramValueUnit};
use super::error::HistogramError;

/// One bin of a [`Histogram`]: a range and what was accumulated in it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct HistogramBin {
    /// The lower bound of the bin's range, in the histogram's range unit.
    pub lower_bound: f64,
    /// The upper bound of the bin's range, in the histogram's range unit.
    pub upper_bound: f64,
    /// What was accumulated in the range, in the histogram's value unit. Never
    /// negative.
    pub value: f64,
}

impl HistogramBin {
    /// A bin over `lower_bound` to `upper_bound` holding `value`.
    ///
    /// Nothing is checked here: [`Histogram::new`] judges every bin it is given.
    #[must_use]
    pub const fn new(lower_bound: f64, upper_bound: f64, value: f64) -> Self {
        Self {
            lower_bound,
            upper_bound,
            value,
        }
    }
}

/// A distribution of one quantity over the life of one battery, **as recorded**:
/// the bins are the ones the recorder chose, and no bin is derived from another
/// or from the dated readings that may sit beside it.
///
/// Annex XIII point 4(d) of Regulation (EU) 2023/1542 lists the use history of an
/// individual battery, and the operating environmental conditions and the state
/// of charge are among its items. A battery management system that accumulates
/// those in bins holds a histogram rather than a series of readings, and a series
/// cannot be turned back into the bins it never had.
///
/// This is the general form. Under `usageHistory` a histogram is a
/// [`TemperatureHistogram`](super::TemperatureHistogram) or a
/// [`StateOfChargeHistogram`](super::StateOfChargeHistogram), which pin the range unit to
/// the quantity the key names.
///
/// A histogram has at least one bin and no bin holds a negative value; both the
/// schema and this type refuse a histogram that breaks either. Neither checks that
/// a bin's lower bound is below its upper bound, or that bins do not overlap: the
/// schema language has no way to compare two members, so a rule only the type
/// enforced would make a document that validates and then fails to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "HistogramWire")]
pub struct Histogram {
    range_unit: AsWritten<HistogramRangeUnit>,
    value_unit: AsWritten<HistogramValueUnit>,
    bins: Vec<HistogramBin>,
}

impl Histogram {
    /// Build a histogram, refusing one with no bin and one with a bin value that is
    /// negative or a figure that is not a finite number.
    ///
    /// # Errors
    ///
    /// [`HistogramError::NoBins`], [`HistogramError::NegativeBinValue`] or
    /// [`HistogramError::NotFinite`], the last two naming the first bin at fault.
    pub fn new(
        range_unit: HistogramRangeUnit,
        value_unit: HistogramValueUnit,
        bins: Vec<HistogramBin>,
    ) -> Result<Self, HistogramError> {
        Self::judged(range_unit.into(), value_unit.into(), bins)
    }

    fn judged(
        range_unit: AsWritten<HistogramRangeUnit>,
        value_unit: AsWritten<HistogramValueUnit>,
        bins: Vec<HistogramBin>,
    ) -> Result<Self, HistogramError> {
        if bins.is_empty() {
            return Err(HistogramError::NoBins);
        }
        for (at, bin) in bins.iter().enumerate() {
            if !(bin.lower_bound.is_finite()
                && bin.upper_bound.is_finite()
                && bin.value.is_finite())
            {
                return Err(HistogramError::NotFinite { bin: at });
            }
            if bin.value < 0.0 {
                return Err(HistogramError::NegativeBinValue { bin: at });
            }
        }
        Ok(Self {
            range_unit,
            value_unit,
            bins,
        })
    }

    /// This histogram with its units as the schema versions before v3.0.0 wrote them, for a passport
    /// that declares one of those. See [`AsWritten::earlier`].
    #[must_use]
    pub fn in_earlier_words(self) -> Self {
        Self {
            range_unit: AsWritten::earlier(self.range_unit()),
            value_unit: AsWritten::earlier(self.value_unit()),
            ..self
        }
    }

    /// The unit the bins' bounds are stated in.
    #[must_use]
    pub const fn range_unit(&self) -> HistogramRangeUnit {
        self.range_unit.value()
    }

    /// The unit each bin's value is stated in.
    #[must_use]
    pub const fn value_unit(&self) -> HistogramValueUnit {
        self.value_unit.value()
    }

    /// The bins, in the order they were recorded.
    #[must_use]
    pub fn bins(&self) -> &[HistogramBin] {
        &self.bins
    }
}

/// What a histogram is read from, before it is judged.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HistogramWire {
    range_unit: AsWritten<HistogramRangeUnit>,
    value_unit: AsWritten<HistogramValueUnit>,
    bins: Vec<HistogramBin>,
}

impl TryFrom<HistogramWire> for Histogram {
    type Error = HistogramError;

    fn try_from(wire: HistogramWire) -> Result<Self, Self::Error> {
        Self::judged(wire.range_unit, wire.value_unit, wire.bins)
    }
}
