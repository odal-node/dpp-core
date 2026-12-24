//! The registry's product groups, by the codes it names them with.
//!
//! The registry has its own vocabulary for a product group, separate from this
//! workspace's: it lists groups at
//! [`PRODUCT_GROUPS_PATH`](crate::PRODUCT_GROUPS_PATH), each with a `code` and
//! its sub-groups, and a registration names its group by that code. A
//! registration filed under this workspace's own name for the group would name a
//! group the registry does not have.

mod code;
mod sub_group;
#[cfg(test)]
mod tests;

pub(crate) use code::needs_sub_group;
pub use code::{PRODUCT_GROUP_BATTERIES, registry_product_group, registry_product_sub_group};
pub use sub_group::ProductSubGroup;
