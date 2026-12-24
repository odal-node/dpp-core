//! JSON Schema + cross-field validation for product group-specific DPP data.
//!
//! The schema step resolves against the crate's **embedded**
//! [`VersionedSchemaRegistry`](crate::schemas::VersionedSchemaRegistry) — built
//! once from the compile-time schemas — at the version the
//! [`ProductGroupCatalog`](crate::ProductGroupCatalog) marks current for the product group; there
//! are no per-product group validators and no hardcoded versions here. Schemas
//! registered at runtime into a separate registry instance are **not** seen by
//! these free functions (nor by `Passport::validate`); validate against those
//! through that registry directly (its fail-closed `validate_strict`).
//!
//! The rules a schema cannot express each product group states in its own file, as
//! [`ProductGroupPayload::cross_field_errors`](crate::product_group::ProductGroupPayload::cross_field_errors).
//!
//! **Note**: excluded from wasm32 builds since jsonschema depends on reqwest's
//! blocking API.
//!
//! ## Module layout
//!
//! - [`validator`] — the [`ProductGroupValidator`] trait + [`ProductGroupValidatorRegistry`]
//!   extensibility seam (a port-like abstraction, different change-cadence).
//! - [`functions`] — the `validate_*` free functions (schema + cross-field).
//! - [`batch`] — batch validation over multiple product group-data items.
//! - [`personal_data`] — the write-time check that a field able to hold personal
//!   data carries the operator's statement about it.

#[cfg(not(target_arch = "wasm32"))]
pub mod batch;
#[cfg(not(target_arch = "wasm32"))]
pub mod functions;
#[cfg(not(target_arch = "wasm32"))]
pub mod personal_data;
#[cfg(not(target_arch = "wasm32"))]
pub mod validator;

#[cfg(test)]
mod tests;

#[cfg(not(target_arch = "wasm32"))]
pub use batch::{BatchValidationItem, batch_errors, validate_product_group_data_batch};
#[cfg(not(target_arch = "wasm32"))]
pub use functions::{
    validate_passport, validate_product_group_data, validate_product_group_data_with_registry,
    validate_raw_product_group_data,
};
#[cfg(not(target_arch = "wasm32"))]
pub use personal_data::{PERSONAL_DATA_MARK, check_personal_data, personal_data_marks};
#[cfg(not(target_arch = "wasm32"))]
pub use validator::{ProductGroupValidator, ProductGroupValidatorRegistry};

// `FieldError` and `ValidationErrors` live in `crate::error::field`
// (wasm-safe) so `DppError` can carry structured validation detail.
