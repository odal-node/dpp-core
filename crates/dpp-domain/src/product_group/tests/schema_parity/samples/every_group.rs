//! The samples of all the typed product groups, together.

use super::{
    aluminium, battery, construction, detergent, electronics, furniture, mattress, steel, textile,
    toy, tyre,
};
use crate::product_group::ProductGroupData;

/// One fully populated sample per typed product group.
pub(in crate::product_group::tests) fn fully_populated_samples() -> Vec<ProductGroupData> {
    vec![
        battery::battery(),
        textile::textile(),
        steel::steel(),
        electronics::electronics(),
        construction::construction(),
        tyre::tyre(),
        toy::toy(),
        aluminium::aluminium(),
        furniture::furniture(),
        mattress::mattress(),
        detergent::detergent(),
    ]
}
