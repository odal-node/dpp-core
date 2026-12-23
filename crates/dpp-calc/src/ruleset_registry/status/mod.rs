//! Machine-readable calculator status map.
//!
//! The authoritative answer to "which product group–methodology metrics can be computed
//! today vs. which are awaiting a delegated act?", for a compliance-readiness
//! view or an integration asking what this build can determine.
//!
//! **Nothing in this workspace calls it but the drift guards** in `tests/resolve.rs`,
//! which keep this table and the `resolve_*` row tables from disagreeing.
//!
//! **Status is derived, never declared.** Each entry names the ruleset that
//! implements it; whether that ruleset is in force comes from the ruleset's own
//! [`Effectivity`](crate::ruleset::Effectivity). An earlier version of this file restated "pending" in a
//! second place, hand-maintained alongside the rulesets themselves — two
//! sources for one fact, free to drift apart.

mod availability;
mod battery;
mod electronics;
mod entry;
mod implementation;
mod map;

pub use availability::CalculatorStatus;
pub use entry::ProductGroupCalculatorEntry;
pub use implementation::CalculatorImpl;
pub use map::product_group_calculator_map;
