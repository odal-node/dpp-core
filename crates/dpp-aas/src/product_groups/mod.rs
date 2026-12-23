//! The submodels of a passport: one file for each product group with a typed mapper, the
//! ones every passport gets in `shared`, and `dispatch`, which picks by product group.

mod battery;
mod dispatch;
mod electronics;
mod shared;
mod textile;

pub(crate) use dispatch::build_product_group_submodel;
pub(crate) use shared::{
    build_environmental_impact_submodel, build_manufacturer_submodel,
    build_material_composition_submodel, build_product_identification_submodel,
    build_repairability_submodel,
};
