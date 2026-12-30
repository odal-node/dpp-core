//! The identifiers this crate writes as an AAS `semanticId`.
//!
//! Every identifier below is either in our own `urn:odal-node:` namespace or is
//! a third-party identifier that was verified against its authority's own
//! published source. There is deliberately no third category.
//!
//! This crate currently emits none. The gate and the record of what was
//! evaluated and not adopted both live in `dpp-vocab` now — see
//! `dpp_vocab::is_own` for the namespace test and the `idta`, `eclass` and
//! `catena-x-battery-pass` vocabulary records for what was checked and why it
//! was refused.
//!
//! Six identifiers claiming IDTA and ECLASS authority were removed on
//! 2026-07-29 because they were wrong — not stale, wrong. IDTA semanticIds are
//! name-based (`https://admin-shell.io/idta/nameplate/3/0/Nameplate`,
//! `.../idta/CarbonFootprint/CarbonFootprint/1/0`); the removed ones used a
//! `admin-shell.io/IDTA/<specification-document-number>/<v>/<v>` form that IDTA
//! does not use, so no consumer would have resolved them. The ECLASS IRDI
//! additionally carried Code Space Identifier `01` (Classification Class) while
//! being used as a Property semanticId, where `02` is the Property space.
//!
//! Adopting the *correct* IDTA identifiers is a separate change and needs each
//! template's field set compared against ours first. Coining an honest
//! `urn:odal-node:` identifier is not a lesser option: it says "this is our
//! concept" truthfully, where a wrong IRDI says "this is IDTA's concept"
//! falsely, to a machine.

mod properties;
mod submodels;

pub use properties::*;
pub use submodels::*;
