//! [`AnnexITable`] and [`annex_i_table`] — a report as Annex I presents it.

use serde::{Deserialize, Serialize};

use super::column::AnnexIColumn;
use super::field::AnnexIField;
use super::header::AnnexIHeader;
use super::headings;
use super::row::AnnexIRow;
use crate::unsold_goods::UnsoldGoodsReport;

/// The Annex I table of a disclosure, every cell already formatted.
///
/// **Commission Implementing Regulation (EU) 2026/2, Art. 2(1):** "The visual
/// presentation and content of the disclosure … shall comply with the format set
/// out in Annex I." This is that format's content and wording, with nothing left
/// for a host to decide: the header block, the column headings and their groups,
/// one row per line, and the two narrative rows. How they are drawn (HTML, PDF,
/// a spreadsheet) is the host's.
///
/// It serialises, so a host that wants the table as JSON has it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnexITable {
    /// The rows above the table.
    pub header: AnnexIHeader,
    /// The columns, in the act's order.
    pub columns: Vec<AnnexIColumn>,
    /// One row per line of the report, in the report's order.
    pub rows: Vec<AnnexIRow>,
    /// "Measures taken to prevent the destruction of unsold consumer products".
    pub measures_taken: AnnexIField,
    /// "Measures planned to prevent the destruction of unsold consumer products".
    pub measures_planned: AnnexIField,
}

/// Present a report in the Annex I format.
///
/// Presents what the report holds. A report whose treatment split does not total
/// 100, a consolidated disclosure that lists no undertaking, or a line with no
/// CN code is still presented as it stands; the lints are what report them
/// ([`lint_unsold_goods_report`](crate::lint::lint_unsold_goods_report)).
#[must_use]
pub fn annex_i_table(report: &UnsoldGoodsReport) -> AnnexITable {
    AnnexITable {
        header: AnnexIHeader::from_report(report),
        columns: AnnexIColumn::all(),
        rows: report.lines.iter().map(AnnexIRow::from_line).collect(),
        measures_taken: AnnexIField::new(headings::MEASURES_TAKEN, report.measures_taken.clone()),
        measures_planned: AnnexIField::new(
            headings::MEASURES_PLANNED,
            report.measures_planned.clone(),
        ),
    }
}
