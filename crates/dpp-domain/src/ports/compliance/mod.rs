//! Open-core compliance boundary — strategy and registry traits.
//!
//! This module defines the seam through which a host supplies compliance
//! determinations, whether its implementation is open or proprietary.
//!
//! The Apache-2.0 default is `PassthroughRegistry`, which returns
//! manufacturer-supplied values verbatim without computing any scores. It is the
//! only implementation this crate ships.
//!
//! A host can wire its own `ComplianceRegistry`, or register its own
//! `ComplianceStrategy` for a single product group, from a separate Cargo
//! workspace without forking this crate.
//!
//!
//! The value objects these traits produce — `ComplianceResult` and friends —
//! are domain values, not ports, and live in [`crate::compliance`].
//! They are **not** re-exported here: a second path to the same type is what
//! let a tier-2 aggregate import tier 4 in the first place (CODE-LAYOUT.md §1).

mod registry;
mod strategy;

pub use registry::ComplianceRegistry;
pub use strategy::ComplianceStrategy;
