//! A passport's data for each product group.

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

pub(crate) use battery::battery_case;
pub(crate) use electronics::electronics_data;
pub(crate) use every_group::all_product_group_cases;
