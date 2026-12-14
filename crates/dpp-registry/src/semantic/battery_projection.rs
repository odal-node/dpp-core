//! [`BatteryProjection`] — a battery passport's Commission documents, and what they leave out.

use std::collections::BTreeMap;

use serde_json::Value;

use super::{AccessLevel, Omitted, Subgroup};

/// A battery passport projected into the Commission's battery model.
///
/// The model judges a whole passport one level at a time, so the projection gives
/// one document per access level for the passport's subgroup. Each document is a
/// JSON object keyed by the model's element names.
#[derive(Debug, Clone, PartialEq)]
pub struct BatteryProjection {
    /// The subgroup the battery's category selects.
    pub subgroup: Subgroup,
    /// One document per access level, in the model's own key names.
    pub documents: BTreeMap<AccessLevel, Value>,
    /// Every Commission element the documents do not carry, with its reason.
    pub omitted: Vec<Omitted>,
}
