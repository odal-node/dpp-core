//! [`AnnexIColumn`] — a column of the Annex I table, and the groups it sits under.

use serde::{Deserialize, Serialize};

use super::headings;

/// One column heading of the Annex I table.
///
/// The act groups its last six columns: all of them sit under "Waste treatment
/// operations", and recycling, other recovery, disposal and total destruction
/// also sit under "Destruction". [`Self::groups`] lists the groups a column sits
/// under, outermost first, so a host draws the spanning headings without knowing
/// which columns the act groups.
///
/// The columns of a table are in the act's order, and a row's
/// [`cells`](super::AnnexIRow::cells) are in the same order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnexIColumn {
    /// The act's wording for the column, with its note letter where it has one.
    pub heading: String,
    /// The headings that span this column, outermost first. Empty for a column
    /// outside every group.
    pub groups: Vec<String>,
}

impl AnnexIColumn {
    /// How many columns the table has.
    pub(super) const COUNT: usize = 12;

    /// The twelve columns, in the order Annex I prints them.
    pub(super) fn all() -> Vec<Self> {
        let column = |heading: &str, groups: &[&str]| Self {
            heading: heading.to_owned(),
            groups: groups.iter().map(|g| (*g).to_owned()).collect(),
        };
        let treatment = [headings::GROUP_WASTE_TREATMENT];
        let destruction = [headings::GROUP_WASTE_TREATMENT, headings::GROUP_DESTRUCTION];
        vec![
            column(headings::COLUMN_PRODUCT_CATEGORY, &[]),
            column(headings::COLUMN_DESCRIPTION, &[]),
            column(headings::COLUMN_UNITS, &[]),
            column(headings::COLUMN_WEIGHT, &[]),
            column(headings::COLUMN_PACKAGING, &[]),
            column(headings::COLUMN_REASON, &[]),
            column(headings::COLUMN_PREPARING_FOR_REUSE, &treatment),
            column(headings::COLUMN_RECYCLING, &destruction),
            column(headings::COLUMN_OTHER_RECOVERY, &destruction),
            column(headings::COLUMN_DISPOSAL, &destruction),
            column(headings::COLUMN_TOTAL_DESTRUCTION, &destruction),
            column(headings::COLUMN_UNKNOWN, &treatment),
        ]
    }
}
