//! [`SelfDischargeReading`] and [`SelfDischargeUnit`] — one dated self-discharge rate, with the unit it was measured in.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The unit a self-discharge rate was measured in.
///
/// The unit travels with each rate, because a rate measured over a month and one
/// measured over a year are not the same figure and nothing in the number says which
/// it is. The two are never converted into each other when stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub enum SelfDischargeUnit {
    /// Percent of the charge lost per month.
    PercentPerMonth,
    /// Percent of the charge lost per year.
    PercentPerYear,
}

/// One self-discharge rate of one battery, with the moment it was measured and the unit
/// it was measured in.
///
/// Annex VII Part A item 4 of Regulation (EU) 2023/1542 has stationary battery energy
/// storage systems and LMT batteries report *the evolution* of the self-discharging
/// rates, which is a series and not one figure. The series is held beside, and not in
/// place of, `self_discharge_rate_pct_per_month` of the same parameter set, which stays
/// the current rate and carries the item's unconditional duty.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct SelfDischargeReading {
    /// When the rate was measured.
    pub recorded_at: DateTime<Utc>,
    /// The rate, never negative, in `unit`.
    pub value: f64,
    /// The unit `value` was measured in.
    pub unit: SelfDischargeUnit,
}

impl SelfDischargeReading {
    /// A rate of `value`, in `unit`, measured at `recorded_at`.
    #[must_use]
    pub const fn new(recorded_at: DateTime<Utc>, value: f64, unit: SelfDischargeUnit) -> Self {
        Self {
            recorded_at,
            value,
            unit,
        }
    }
}
