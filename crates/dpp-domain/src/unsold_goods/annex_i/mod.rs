//! The disclosure as Annex I of Implementing Regulation (EU) 2026/2 presents it.
//!
//! [`UnsoldGoodsReport`](super::UnsoldGoodsReport) holds the content of a
//! disclosure. Art. 2(1) of the act binds its "visual presentation and content" to
//! Annex I, so a disclosure also has a prescribed presentation: a header block, a
//! table of columns, one row per line, and two narrative rows, with numbers,
//! estimates, dates and percentages written in the way Section 2 and its notes
//! require. [`annex_i_table`] produces that presentation with every cell already
//! formatted, so a host can render it as HTML, PDF or anything else without making
//! a formatting decision.
//!
//! - [`table`] — [`AnnexITable`] and [`annex_i_table`], the one function that
//!   presents a report.
//! - [`header`] / [`field`] — [`AnnexIHeader`], the rows above the table, made of
//!   [`AnnexIField`]s, which the two narrative rows are made of too.
//! - [`mod@column`] / [`row`] — [`AnnexIColumn`], the column headings and the group
//!   each sits under, and [`AnnexIRow`], one line of the report.
//! - [`mod@format`] — one function for each formatting rule, each citing its
//!   provision.
//! - [`headings`] — every word of the act's English wording this module writes.
//!   A translation, or a correction to the act, changes that file alone.
//!
//! # Reported, not refused
//!
//! A report whose treatment split does not total 100 is presented as it stands:
//! the table shows what was disclosed, and
//! [`lint_unsold_goods_report`](crate::lint::lint_unsold_goods_report) is what says
//! it does not add up.
//!
//! # What is not here
//!
//! No markup and no layout. The act prints checkboxes, a rotated heading row and
//! superscript note letters; this module gives the words and the values and leaves
//! how they are drawn to the host. The note letters are written in the headings as
//! the act's text carries them, in parentheses after the heading.

pub mod column;
pub mod field;
pub mod format;
pub mod header;
pub mod headings;
pub mod row;
pub mod table;

#[cfg(test)]
mod tests;

pub use column::AnnexIColumn;
pub use field::AnnexIField;
pub use format::{
    format_cn_codes, format_date, format_packaging, format_percentage, format_quantity,
    format_reason, format_total_destruction, format_whole_number,
};
pub use header::AnnexIHeader;
pub use row::AnnexIRow;
pub use table::{AnnexITable, annex_i_table};
