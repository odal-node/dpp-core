//! [`UsageHistory`] — Annex XIII point 4 individual-item usage data.

use serde::{Deserialize, Serialize};

use super::environmental_reading::EnvironmentalReading;
use super::pinned_histograms::{StateOfChargeHistogram, TemperatureHistogram};
use super::state_of_charge_reading::StateOfChargeReading;
use crate::localized_text::LocalizedText;

/// Recorded use history of one physical battery — Annex XIII point 4(d).
///
/// The Commission's guidance makes the four points of 4(d) mandatory *"as soon as the battery starts
/// to be used"*, for every category. The schema cannot ask whether it has been, so nothing here is
/// required by the schema, and a first publish asks for it.
///
/// **`negativeEvents` deliberately does not duplicate [`HarmfulEvents`](crate::product_group::HarmfulEvents).**
/// Annex VII Part B item 4 already requires harmful-event tracking as part of
/// the expected-lifetime parameter set, and this annex asks for the same
/// underlying facts under a different heading. Where a battery reports Part B
/// figures, [`ExpectedLifetime::harmful_events`](crate::product_group::ExpectedLifetime::harmful_events) is the structured home and
/// this field carries what does not fit it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct UsageHistory {
    /// The number of **full** charging and discharging cycles. The charging cycles and
    /// the discharging cycles counted on their own are [`charging_cycles`](Self::charging_cycles)
    /// and [`discharging_cycles`](Self::discharging_cycles), which are not read as this
    /// count and do not add up to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge_discharge_cycles: Option<u32>,
    /// The number of charging cycles, counted on their own. Optional and voluntary beside
    /// [`charge_discharge_cycles`](Self::charge_discharge_cycles), which carries the duty
    /// of Annex XIII point 4(d) to state the number of cycles.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charging_cycles: Option<u32>,
    /// The number of discharging cycles, counted on their own. Optional and voluntary
    /// beside [`charge_discharge_cycles`](Self::charge_discharge_cycles), as
    /// [`charging_cycles`](Self::charging_cycles) is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discharging_cycles: Option<u32>,
    /// **Legacy.** Negative events, such as accidents, as a list of texts with no language.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value, and so a
    /// build that knows only this key still reads a passport that carries it. It is never
    /// given a language and the Commission's projection leaves it out. New passports
    /// populate [`negative_events_description`](Self::negative_events_description).
    ///
    /// Marked as able to hold personal data, and a statement about it applies to this key
    /// alone: the successor has a statement of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_events: Option<Vec<String>>,
    /// The negative events, such as accidents, as **one** text keyed by language, for Annex
    /// XIII point 4(d). Supersedes [`negative_events`](Self::negative_events).
    ///
    /// One text for each language, as the Commission's semantic model holds the value, and
    /// not a list: adding an event is an amendment of the text. Named for the
    /// Commission's element `negativeEvents`, which the legacy key already uses at this
    /// position. Describe the event and what it did to the battery, not the people involved.
    /// A used battery with no such event says so in the text.
    ///
    /// Marked as able to hold personal data, as the legacy key is, and **a statement about
    /// the legacy key does not cover it**: it needs its own entry in the passport's
    /// personal data statements. See [`LocalizedText`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub negative_events_description: Option<LocalizedText>,
    /// Periodically recorded operating environmental conditions, including
    /// temperature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operating_conditions: Option<Vec<EnvironmentalReading>>,
    /// Periodically recorded state of charge, as a percentage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_of_charge: Option<Vec<StateOfChargeReading>>,
    /// The operating temperature of the battery as a histogram, in the bins its
    /// recorder chose. It stands beside [`operating_conditions`](Self::operating_conditions),
    /// and either of the two states the operating environmental conditions of Annex XIII
    /// point 4(d). This one is never read from or turned into those readings. One histogram, since another would say which of the two it replaces.
    /// Its bounds are in degrees Celsius, and in no other unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature_histogram: Option<TemperatureHistogram>,
    /// The state of charge of the battery as a histogram, in the bins its recorder chose.
    /// It stands beside [`state_of_charge`](Self::state_of_charge), and either of the two
    /// meets Annex XIII point 4(d). This one is neither read from nor turned into those readings. Its bounds are in percent, and in no other unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_of_charge_histogram: Option<StateOfChargeHistogram>,
}
