//! [`WasteBatteryManagement`] — the Art. 74(1) waste-battery information, item by item.

use serde::{Deserialize, Serialize};

/// The information on the prevention and management of waste batteries that
/// Art. 74(1) points (a) to (f) of Regulation (EU) 2023/1542 requires, and that
/// Annex XIII point 1(s) puts in the publicly accessible tier of the passport.
///
/// Ten items, each plain text. The regulation asks for several distinct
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
/// The members hold text with no language recorded.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct WasteBatteryManagement {
    /// The role of end-users in contributing to waste prevention.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_user_role_in_waste_prevention: Option<String>,
    /// The role of end-users in contributing to the separate collection of waste
    /// batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_user_role_in_separate_collection: Option<String>,
    /// The separate collection points available to end-users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separate_collection_points: Option<String>,
    /// The take-back and collection points available to end-users.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take_back_collection_points: Option<String>,
    /// The facilities for preparation for re-use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preparation_for_reuse_facilities: Option<String>,
    /// The facilities for preparation for repurposing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preparation_for_repurposing_facilities: Option<String>,
    /// The facilities that treat waste batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_treatment_facilities: Option<String>,
    /// The safety instructions for handling waste batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_safety_instructions: Option<String>,
    /// The meaning of the labels and symbols on the battery.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_label_symbol_meaning: Option<String>,
    /// The impact of the substances in the battery on the environment, on human
    /// health and on safety.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_substances_impact: Option<String>,
}
