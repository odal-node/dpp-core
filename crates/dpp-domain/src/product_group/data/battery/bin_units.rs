//! [`HistogramRangeUnit`] and [`HistogramValueUnit`] — the units a [`Histogram`](super::Histogram) is stated in.

use serde::{Deserialize, Serialize};

use super::as_written::EarlierWords;

/// The unit the bounds of a histogram's bins are stated in.
///
/// Core states a quantity's unit in its field name (`temperatureC`,
/// `stateOfChargePct`). A histogram's bounds sit in one array and cannot carry a
/// name each, so the unit is a member of the histogram and a closed list: a unit
/// that is free text could not be told from another spelling of the same unit,
/// and a reader could not rely on any of them. Which unit is right follows from the
/// quantity, and the key a histogram sits under fixes the quantity, so each key allows
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum HistogramRangeUnit {
    /// Degrees Celsius, for a temperature.
    #[serde(rename = "degreeCelsius")]
    Celsius,
    /// Percent, for a state of charge.
    Percent,
}

impl EarlierWords for HistogramRangeUnit {
    const EARLIER_WORDS: &'static [(Self, &'static str)] = &[(Self::Celsius, "celsius")];
}

/// The unit the value of each bin of a histogram is stated in: what was
/// accumulated in the bin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum HistogramValueUnit {
    /// The hours the battery spent in the bin's range.
    #[serde(rename = "hour")]
    Hours,
    /// The share of the recorded time, as a percentage, the battery spent in the
    /// bin's range.
    Percent,
}

impl EarlierWords for HistogramValueUnit {
    const EARLIER_WORDS: &'static [(Self, &'static str)] = &[(Self::Hours, "hours")];
}
