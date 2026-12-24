//! Passport plausibility lint dispatch — maps [`ProductGroupData`](crate::product_group::ProductGroupData) onto the
//! `dpp-rules::lint` pack and carries the owned, serialisable wire types that are kept
//! on [`crate::passport::Passport::lint_result`].
//!
//! Unlike [`crate::ports::compliance`], there is no pluggable strategy here:
//! the lint pack ships directly in `dpp-rules` and is not an extension seam.

mod battery;
mod dispatch;
mod finding;
mod result;
mod svhc;
#[cfg(test)]
mod tests;
mod textile;
mod unsold_goods;

pub use dispatch::lint_product_group_data;
pub use finding::{LintFinding, LintSeverity};
pub use result::LintResult;
pub use unsold_goods::{lint_discard_record, lint_unsold_goods_report};
