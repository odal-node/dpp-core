//! [`HarmfulEvents`] — counts of events known to shorten battery life.

use serde::{Deserialize, Serialize};

/// Harmful events tracked under Annex VII Part B item 4.
///
/// The annex says *"the tracking of harmful events, **such as** the number of
/// deep discharge events, time spent in extreme temperatures, time spent
/// charging in extreme temperatures"*. "Such as" makes that list illustrative,
/// not closed — so every field here is optional, and an implementation tracking
/// a further event type is conforming, not extending.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct HarmfulEvents {
    /// Number of deep discharge events.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deep_discharge_events: Option<u32>,
    /// Cumulative hours spent outside the battery's rated temperature range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_in_extreme_temperature: Option<f64>,
    /// Cumulative hours spent *charging* outside that range.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_charging_in_extreme_temperature: Option<f64>,
    /// Cumulative hours spent above the upper bound of the battery's temperature range
    /// (attribute 94 of CIRPASS-2's long list). Voluntary: the time in extreme temperatures
    /// that Annex VII Part B item 4 names is carried by
    /// [`hours_in_extreme_temperature`](Self::hours_in_extreme_temperature), which is not
    /// read as the sum of this and the next.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_above_temperature_range: Option<f64>,
    /// Cumulative hours spent below the lower bound of that range (attribute 95). Voluntary,
    /// as [`hours_above_temperature_range`](Self::hours_above_temperature_range) is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_below_temperature_range: Option<f64>,
    /// Cumulative hours spent *charging* above the upper bound of that range (attribute 96).
    /// Voluntary: the time charging in extreme temperatures that Annex VII Part B item 4
    /// names is carried by
    /// [`hours_charging_in_extreme_temperature`](Self::hours_charging_in_extreme_temperature).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_charging_above_temperature_range: Option<f64>,
    /// Cumulative hours spent *charging* below the lower bound of that range (attribute 97).
    /// Voluntary, as
    /// [`hours_charging_above_temperature_range`](Self::hours_charging_above_temperature_range)
    /// is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours_charging_below_temperature_range: Option<f64>,
    /// Number of overcharge events: the occasions the voltage rose above the upper operating
    /// limit the passport states (attribute 99). Voluntary: Annex VII Part B item 4 lists
    /// harmful events "such as", so naming this one is conforming and no existing field
    /// carries it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub overcharge_events: Option<u32>,
}
