//! [`WasteBatteryManagement`] — the Art. 74(1) waste-battery information, item by item.

use serde::{Deserialize, Serialize};

use crate::localized_text::LocalizedText;

/// The information on the prevention and management of waste batteries that
/// Art. 74(1) points (a) to (f) of Regulation (EU) 2023/1542 requires, and that
/// Annex XIII point 1(s) puts in the publicly accessible tier of the passport.
///
/// Ten items, each a text keyed by language ([`LocalizedText`]). The regulation asks for several distinct
/// pieces of information, and one string could not say which text answers which
/// of them, so each has its own member. All ten are owed by every category; the
/// battery requirement table says so, one row per member, and the schema leaves
/// each optional so that a draft can be written one item at a time.
///
/// **Not a reading of [`BatteryData::waste_battery_information`](super::BatteryData::waste_battery_information).**
/// That field holds one text, written before the information was split, and says
/// nothing about which item it answers. It is kept as it was and is never read
/// as any one of these.
///
/// Each item states its text in one or more languages, as the European Commission's semantic
/// model for batteries (version 1.0.0) keys each of the ten by language. A tag is a two-letter
/// ISO 639-1 language and a two-letter ISO 3166-1 country, such as `en-IE`. Which languages a
/// market asks for is not decided here: an item holds what the operator stated.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct WasteBatteryManagement {
    /// The role of end-users in contributing to waste prevention.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_user_role_in_waste_prevention: Option<LocalizedText>,
    /// The role of end-users in contributing to the separate collection of waste
    /// batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_user_role_in_separate_collection: Option<LocalizedText>,
    /// The separate collection points available to end-users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separate_collection_points: Option<LocalizedText>,
    /// The take-back and collection points available to end-users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take_back_collection_points: Option<LocalizedText>,
    /// The facilities for preparation for re-use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preparation_for_reuse_facilities: Option<LocalizedText>,
    /// The facilities for preparation for repurposing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preparation_for_repurposing_facilities: Option<LocalizedText>,
    /// The facilities that treat waste batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_treatment_facilities: Option<LocalizedText>,
    /// The safety instructions for handling waste batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_safety_instructions: Option<LocalizedText>,
    /// The meaning of the labels and symbols on the battery.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_label_symbol_meaning: Option<LocalizedText>,
    /// The impact of the substances in the battery on the environment, on human
    /// health and on safety.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_substances_impact: Option<LocalizedText>,
}
