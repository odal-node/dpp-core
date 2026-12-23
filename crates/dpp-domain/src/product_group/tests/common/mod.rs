//! Product-group data the tests share: a schema-valid instance of each group.

mod aluminium;
mod battery;
mod construction;
mod detergent;
mod electronics;
mod furniture;
mod mattress;
mod steel;
mod textile;
mod toy;
mod tyre;

pub(super) use aluminium::sample_aluminium_data;
pub(super) use battery::minimal_battery_data;
pub(super) use construction::sample_construction_data;
pub(super) use detergent::sample_detergent_data;
pub(super) use electronics::sample_electronics_data;
pub(super) use furniture::sample_furniture_data;
pub(super) use mattress::sample_mattress_data;
pub(super) use steel::sample_steel_data;
pub(super) use textile::{cotton_fibre, polyester_fibre, test_textile_data};
pub(super) use toy::sample_toy_data;
pub(super) use tyre::sample_tyre_data;
