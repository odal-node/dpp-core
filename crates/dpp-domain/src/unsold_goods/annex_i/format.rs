//! One function for each rule of Annex I that decides how a value is written.
//!
//! **Commission Implementing Regulation (EU) 2026/2, Annex I.** Section 2 fixes how
//! numbers are written, the notes fix how an estimate, a derived figure and a
//! reason are, and the table fixes the rest. Each function below is one rule and
//! cites where the act states it, so a reviewer can check a rule against the text
//! without reading the table builder, and a correction to a rule changes one
//! function.

use chrono::{Datelike, NaiveDate};

use super::headings;
use crate::identifier::cn_category::CnCategory;
use crate::unsold_goods::{DiscardReason, DiscardedQuantity, WasteTreatmentSplit};

/// A whole number, with no separators.
///
/// **Annex I, Section 2:** "The format of the numbers shall not include
/// separators and the information shall be rounded to the nearest whole number."
/// The quantities of a report are whole numbers already (`u64`), so the rounding
/// is done where a figure is taken in, and this writes the digits alone: `1200`,
/// never `1,200` or `1 200`.
#[must_use]
pub fn format_whole_number(value: u64) -> String {
    value.to_string()
}

/// A quantity, marked with `±` where it is an estimate.
///
/// **Annex I notes (f) and (g):** "Where estimates are used, this should be
/// clarified by accompanying the disclosed value with ‘±’." The marker goes in
/// front of the figure, as [`DiscardedQuantity`]'s own `Display` writes it, and
/// the figure is written by [`format_whole_number`].
#[must_use]
pub fn format_quantity(quantity: DiscardedQuantity) -> String {
    let figure = format_whole_number(quantity.value);
    if quantity.estimated {
        format!("{}{figure}", headings::ESTIMATE_MARKER)
    } else {
        figure
    }
}

/// A date as `dd/mm/yyyy`.
///
/// **Annex I, Section 2**, the two financial year rows, which carry the pattern
/// "(dd/mm/yyyy)". Day and month are two digits, so 5 April 2027 is `05/04/2027`.
#[must_use]
pub fn format_date(date: NaiveDate) -> String {
    format!("{:02}/{:02}/{:04}", date.day(), date.month(), date.year())
}

/// "Yes" or "No" for whether the weight includes packaging.
///
/// **Annex I, Section 2**, the column "Packaging included in the weight of units
/// discarded?", whose cell offers the two answers "Yes" and "No".
#[must_use]
pub fn format_packaging(included: bool) -> &'static str {
    if included {
        headings::YES
    } else {
        headings::NO
    }
}

/// A percentage as a whole number followed by `%`.
///
/// **Annex I, Section 2**, the waste treatment columns, each headed "(in %)" and
/// each cell printed with `%` after the figure; and Section 2's rule on whole
/// numbers, which [`format_whole_number`] writes. The parameter is `u16` so a
/// derived total that a malformed split pushes past 255 is written as it is, not
/// wrapped.
#[must_use]
pub fn format_percentage(percent: u16) -> String {
    format!(
        "{}{}",
        format_whole_number(u64::from(percent)),
        headings::PERCENT_SIGN
    )
}

/// The "Total destruction (in %)" cell, derived from the split, never stored.
///
/// **Annex I note (i):** "Destruction is the sum of recycling, other recovery and
/// disposal." Preparing for reuse and the unknown share are outside it.
/// [`WasteTreatmentSplit::total_destruction_pct`] is that sum, and this writes
/// it: a report has no field for the total, so the cell cannot disagree with the
/// three it is defined by.
#[must_use]
pub fn format_total_destruction(treatment: &WasteTreatmentSplit) -> String {
    format_percentage(treatment.total_destruction_pct())
}

/// The CN codes of a line, in the order given, separated by a comma and a space.
///
/// **Annex I notes (d) and (f):** product categories are disclosed as CN codes in
/// accordance with Art. 3, and a line of items sold together "may, where
/// appropriate, indicate more than one CN code". The act prescribes no separator.
#[must_use]
pub fn format_cn_codes(categories: &[CnCategory]) -> String {
    categories
        .iter()
        .map(CnCategory::as_str)
        .collect::<Vec<_>>()
        .join(headings::CN_CODE_SEPARATOR)
}

/// The reason cell: the point of Del. Reg. (EU) 2026/296 Art. 2 the line cites,
/// then the line's own detail.
///
/// **Annex I note (h):** reasons "shall, where applicable, refer to the reasons
/// listed in delegated acts adopted pursuant to Article 25(5) of Regulation (EU)
/// 2024/1781. A more detailed explanation may be added." The delegated act is
/// Del. Reg. (EU) 2026/296, whose Art. 2 lists the reasons as points (a) to (j).
///
/// - With a point and a detail: the reference, then the detail.
/// - With a point alone: the reference.
/// - With a detail alone, where no derogation applies: the detail, with no
///   reference, because the line does not claim a derogation.
/// - With neither: empty.
///
/// A detail of whitespace alone counts as none.
#[must_use]
pub fn format_reason(reason: Option<DiscardReason>, detail: Option<&str>) -> String {
    let detail = detail.map(str::trim).filter(|d| !d.is_empty());
    let reference =
        reason.map(|r| format!("{} ({})", headings::REASON_REFERENCE, r.article_2_point()));
    match (reference, detail) {
        (Some(reference), Some(detail)) => {
            format!("{reference}{}{detail}", headings::REASON_DETAIL_SEPARATOR)
        }
        (Some(reference), None) => reference,
        (None, Some(detail)) => detail.to_owned(),
        (None, None) => String::new(),
    }
}
