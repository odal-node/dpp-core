//! [`LineDescription`] — the discloser's wording for one line, as it is sent and received.

use serde::{Deserialize, Serialize};

use crate::identifier::CnCategory;

/// The discloser's wording for one line of the table: one entry of
/// [`LineDescriptions`](crate::unsold_goods::LineDescriptions), in a form JSON has.
///
/// That is a map keyed by a list of categories, and a JSON object is keyed by text, so
/// the map itself cannot be sent. A list of these can:
/// [`line_descriptions`](super::line_descriptions) reads one, and
/// [`line_description_list`](super::line_description_list) writes it.
///
/// The type reads leniently and the schema is strict, as for a discard record: the
/// schema ([`LINE_DESCRIPTIONS_SCHEMA_KEY`](crate::unsold_goods::LINE_DESCRIPTIONS_SCHEMA_KEY))
/// is where a list a host takes in is held to its shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineDescription {
    /// Every category the line is filed under, in any order.
    pub cn_categories: Vec<CnCategory>,
    /// The wording. A blank one counts as none, and the line is described by its
    /// categories.
    pub description: String,
}
