//! [`TemperatureHistogram`] and [`StateOfChargeHistogram`] — a [`Histogram`] whose range unit its key fixes.

use serde::{Deserialize, Serialize};

use super::bin_units::{HistogramRangeUnit, HistogramValueUnit};
use super::error::HistogramError;
use super::histogram::{Histogram, HistogramBin};

/// The histogram of the operating temperature of one battery: a [`Histogram`] whose
/// bounds are in degrees Celsius, and in no other unit.
///
/// The key it sits under says which quantity it holds, so only one range unit is right
/// for it. The unit stays on the wire as `rangeUnit`, which keeps a stored document
/// self-describing, and a histogram that states another is refused, on construction and
/// on read, as the schema refuses it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Histogram", into = "Histogram")]
pub struct TemperatureHistogram(Histogram);

impl TemperatureHistogram {
    /// Build the histogram, its bounds in degrees Celsius.
    ///
    /// # Errors
    ///
    /// The refusals of [`Histogram::new`].
    pub fn new(
        value_unit: HistogramValueUnit,
        bins: Vec<HistogramBin>,
    ) -> Result<Self, HistogramError> {
        Histogram::new(HistogramRangeUnit::Celsius, value_unit, bins).map(Self)
    }

    /// The histogram, whose range unit is degrees Celsius.
    #[must_use]
    pub const fn histogram(&self) -> &Histogram {
        &self.0
    }
}

impl TryFrom<Histogram> for TemperatureHistogram {
    type Error = HistogramError;

    fn try_from(histogram: Histogram) -> Result<Self, Self::Error> {
        match histogram.range_unit() {
            HistogramRangeUnit::Celsius => Ok(Self(histogram)),
            _ => Err(HistogramError::RangeUnit {
                expected: HistogramRangeUnit::Celsius,
            }),
        }
    }
}

impl From<TemperatureHistogram> for Histogram {
    fn from(histogram: TemperatureHistogram) -> Self {
        histogram.0
    }
}

/// The histogram of the state of charge of one battery: a [`Histogram`] whose bounds
/// are percentages, and in no other unit. It is pinned as [`TemperatureHistogram`] is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Histogram", into = "Histogram")]
pub struct StateOfChargeHistogram(Histogram);

impl StateOfChargeHistogram {
    /// Build the histogram, its bounds in percent.
    ///
    /// # Errors
    ///
    /// The refusals of [`Histogram::new`].
    pub fn new(
        value_unit: HistogramValueUnit,
        bins: Vec<HistogramBin>,
    ) -> Result<Self, HistogramError> {
        Histogram::new(HistogramRangeUnit::Percent, value_unit, bins).map(Self)
    }

    /// The histogram, whose range unit is percent.
    #[must_use]
    pub const fn histogram(&self) -> &Histogram {
        &self.0
    }
}

impl TryFrom<Histogram> for StateOfChargeHistogram {
    type Error = HistogramError;

    fn try_from(histogram: Histogram) -> Result<Self, Self::Error> {
        match histogram.range_unit() {
            HistogramRangeUnit::Percent => Ok(Self(histogram)),
            _ => Err(HistogramError::RangeUnit {
                expected: HistogramRangeUnit::Percent,
            }),
        }
    }
}

impl From<StateOfChargeHistogram> for Histogram {
    fn from(histogram: StateOfChargeHistogram) -> Self {
        histogram.0
    }
}
