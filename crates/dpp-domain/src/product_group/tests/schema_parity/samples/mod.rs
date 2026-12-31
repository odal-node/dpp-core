//! The fully populated sample of each typed product group: every `Option` set, every
//! nested object filled and every array holding a filled element.
//!
//! The literals name every field of their type, so a field added to a type fails to
//! compile here until its sample sets it.

mod aluminium;
mod battery;
mod construction;
mod detergent;
mod electronics;
mod every_group;
mod furniture;
mod mattress;
mod shared;
mod steel;
mod textile;
mod toy;
mod tyre;

pub(in crate::product_group::tests) use battery::battery;
pub(in crate::product_group::tests) use battery::battery_of_v2_12;
pub(in crate::product_group::tests) use every_group::fully_populated_samples;
pub(super) use shared::gs1_identifier;
