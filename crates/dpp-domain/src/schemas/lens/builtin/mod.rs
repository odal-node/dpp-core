//! The lenses compiled into this crate: one file for each schema family, and the hops
//! several of them share.

mod aluminium;
mod battery;
mod catalogue;
mod construction;
mod detergent;
mod electronics;
mod furniture;
mod mattress;
mod shared;
mod steel;
mod textile;
mod toy;
mod tyre;
mod unsold_goods;

pub(super) use catalogue::builtin_lenses;
