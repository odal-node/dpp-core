//! Payload types shared by more than one product group.
//!
//! Each type here is used by at least two sibling product groups — that is the
//! condition for being in this directory at all (CODE-LAYOUT.md rule 15). A type
//! only one group uses belongs in that group.

mod critical_raw_material;
pub(super) mod cross_field;
mod svhc;

pub use critical_raw_material::CriticalRawMaterial;
pub use cross_field::validate_svhc_substances;
pub use svhc::SvhcSubstance;
