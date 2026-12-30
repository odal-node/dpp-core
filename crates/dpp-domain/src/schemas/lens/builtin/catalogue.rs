//! The compiled-in lens catalogue.

use super::{
    aluminium, battery, construction, detergent, electronics, furniture, mattress, steel, textile,
    toy, tyre, unsold_goods,
};
use crate::schemas::lens::transform::Lens;

/// The compiled-in lenses shipped with core, versioned alongside the schemas
/// they bridge. Each family states its own.
pub(in crate::schemas::lens) fn builtin_lenses() -> Vec<Lens> {
    [
        aluminium::lenses(),
        battery::lenses(),
        construction::lenses(),
        detergent::lenses(),
        electronics::lenses(),
        furniture::lenses(),
        mattress::lenses(),
        steel::lenses(),
        textile::lenses(),
        toy::lenses(),
        tyre::lenses(),
        unsold_goods::lenses(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
