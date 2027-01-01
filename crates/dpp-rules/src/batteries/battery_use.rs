//! Whether a battery has been used, as far as its passport shows.
//!
//! The Commission's guidance lets a new battery leave its state of health and its use without a
//! value (version 5, data points 61 to 66 and 68 to 71), and asks for both once it is used. No
//! field of a passport says that a battery is new, so it is read from what the passport does say.

/// Whether a battery has been used, as far as its passport shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BatteryUse {
    /// The passport states no status and shows no use, so neither can be said.
    #[default]
    NotStated,
    /// The status is `original` and nothing in the passport shows a use.
    New,
    /// The passport shows a use, or has a status that only a used battery gets.
    Used,
}

impl BatteryUse {
    /// The use of a battery whose passport states a status or not, and shows a use or not.
    ///
    /// Three things show one: a status other than `original`, one of [`SIGNS_OF_USE`], and a date of
    /// putting into service that is not the placing date. That date is no sign by itself. A maker
    /// who puts a battery into service for their own use (Regulation (EU) 2023/1542, Art. 3(1),
    /// point 18) states it for a new one.
    #[must_use]
    pub const fn shown(states_a_status: bool, shows_a_use: bool) -> Self {
        match (states_a_status, shows_a_use) {
            (_, true) => Self::Used,
            (true, false) => Self::New,
            (false, false) => Self::NotStated,
        }
    }
}

/// The fields that show a use, by their dotted path. A count shows one when it is above zero, and
/// a text or a reading when there is one. A member of a list stands for that member of each entry.
///
/// A histogram shows one when a bin holds something: the management system of a new battery can
/// give its bins with nothing in them.
pub const SIGNS_OF_USE: &[&str] = &[
    "usageHistory.chargeDischargeCycles",
    "usageHistory.chargingCycles",
    "usageHistory.dischargingCycles",
    "usageHistory.negativeEvents",
    "usageHistory.negativeEventsDescription",
    "usageHistory.operatingConditions",
    "usageHistory.stateOfCharge",
    "usageHistory.temperatureHistogram.bins.value",
    "usageHistory.stateOfChargeHistogram.bins.value",
    "expectedLifetime.energyThroughputKwh",
    "expectedLifetime.capacityThroughputAh",
    "expectedLifetime.harmfulEvents",
    "expectedLifetime.fullEquivalentCycles",
];
