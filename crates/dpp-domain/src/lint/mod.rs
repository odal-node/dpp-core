//! Passport plausibility lint dispatch: maps [`ProductGroupData`](crate::product_group::ProductGroupData)
//! onto the `dpp-rules::lint` pack and answers with the values of [`crate::plausibility`],
//! which are kept on [`crate::passport::Passport::lint_result`].
//!
//! Unlike [`crate::ports::compliance`], there is no pluggable strategy here:
//! the lint pack ships directly in `dpp-rules` and is not an extension seam.

mod battery;
mod convert;
mod dispatch;
mod pack;
mod svhc;
#[cfg(test)]
mod tests;
mod textile;
mod unsold_goods;

pub use dispatch::lint_product_group_data;
pub use pack::run_lint_pack;
pub use unsold_goods::{lint_discard_record, lint_unsold_goods_report};
