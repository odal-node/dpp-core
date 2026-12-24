//! The submodels of a passport: one file for each product group, the ones every passport
//! gets in `shared`, `dispatch`, which picks the mapper, and `bindings`, which lists the
//! templates.

mod aluminium;
mod battery;
mod bindings;
mod construction;
mod detergent;
mod dispatch;
mod electronics;
mod furniture;
mod shared;
mod steel;
mod textile;
mod toy;
mod tyre;

pub(crate) use bindings::submodel_templates;
pub(crate) use dispatch::build_product_group_submodel;
pub(crate) use shared::{
    build_environmental_impact_submodel, build_manufacturer_submodel,
    build_material_composition_submodel, build_product_identification_submodel,
    build_repairability_submodel,
};
