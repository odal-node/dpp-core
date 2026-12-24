//! All the cases, together.

use super::shared::Case;
use super::{
    aluminium, construction, detergent, electronics, furniture, mattress, steel, textile, toy, tyre,
};

/// Every product group's data, paired with its schema version and the expected
/// product group-submodel `idShort`.
pub(crate) fn all_product_group_cases() -> Vec<Case> {
    vec![
        electronics::case(),
        textile::case(),
        steel::case(),
        construction::case(),
        tyre::case(),
        toy::case(),
        aluminium::case(),
        furniture::case(),
        mattress::case(),
        detergent::case(),
    ]
}
