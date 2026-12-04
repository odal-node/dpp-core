//! What a year's delivery and reception documents say against the disclosure.
//!
//! Impl. Reg. (EU) 2026/2 Annex III has a competent national authority verify the
//! disclosed number or weight by requesting "documentation demonstrating the
//! delivery of unsold consumer products to waste treatment operators per financial
//! year", and treats a difference of less than 10 % as compliance. Article 4 has
//! the operator keep that documentation. The parts:
//!
//! - [`figure`] — [`DeliveryFigure`], what one document states. It has its own
//!   versioned schema ([`DELIVERY_FIGURE_SCHEMA_KEY`](super::DELIVERY_FIGURE_SCHEMA_KEY)).
//! - [`document`] — [`CitedDocument`], a figure with the document it came from.
//! - [`totals`] — [`DisclosedTotals`], the figures a disclosure states.
//! - [`comparison`] — [`compare_deliveries`], and the [`DeliveryComparison`] it
//!   reports.
//!
//! The figure is kept beside the document and not inside a discard record, which is
//! unchanged: one delivery note can cover several discards, and one discard can rest
//! on several notes, so splitting a note's figure across records would invent
//! numbers. The check is optional. An operator that states no figure gets a
//! comparison that says so, and nothing is refused.
//!
//! ✅ COMPLIANCE-PIN: Impl. Reg. (EU) 2026/2 Arts. 4 and 5(1) and Annex III, "Verification
//! of the disclosed number or weight of products" (OJ L, 10.2.2026). Read against the
//! Official Journal text.

pub mod comparison;
pub mod document;
pub mod figure;
pub mod totals;

pub use comparison::{DeliveryComparison, FigureComparison, TOLERANCE_PERCENT, compare_deliveries};
pub use document::CitedDocument;
pub use figure::DeliveryFigure;
pub use totals::DisclosedTotals;
