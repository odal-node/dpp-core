//! [`SelfDischargeRate`] — one self-discharge rate, with the unit it is stated in.

use serde::{Deserialize, Serialize};

use super::self_discharge_reading::SelfDischargeUnit;

/// A self-discharge rate of a battery model, with the unit it is stated in.
///
/// The convention of [`SelfDischargeReading`](super::SelfDischargeReading) without the
/// moment of measurement: the unit travels with the rate, because a rate over a month and
/// a rate over a year are not the same figure and nothing in the number says which it is.
/// A rate is never converted into the other unit when it is stored.
///
/// It states the rate of the model when new. A rate measured on one battery at a moment of
/// its life is a reading, which is a different claim and sits in the individual tier.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SelfDischargeRate {
    /// The rate, never negative, in `unit`.
    pub value: f64,
    /// The unit `value` is stated in.
    pub unit: SelfDischargeUnit,
}

impl SelfDischargeRate {
    /// A rate of `value`, in `unit`.
    #[must_use]
    pub const fn new(value: f64, unit: SelfDischargeUnit) -> Self {
        Self { value, unit }
    }
}
