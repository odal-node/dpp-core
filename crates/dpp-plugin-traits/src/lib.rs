//! The contract between a product group plugin and the program that runs it.
//!
//! A plugin is a WebAssembly component. It exports one typed interface, described
//! in [`WIT`], and imports nothing: it computes, and has no way to do anything
//! else. Product data crosses the boundary as JSON text, because the product
//! group's JSON schema is what defines its shape. Everything else is typed.
//!
//! This crate holds the interface file and the same types in plain Rust. A plugin
//! author implements [`DppProductGroupPlugin`] and lets `dpp-plugin-sdk` build the
//! component. A host generates its own bindings from [`WIT`] and converts to the
//! types here.
//!
//! ## Before a host runs a plugin
//!
//! 1. [`check_contract`], on the names of the component's imports and exports. No
//!    code of the plugin has run at this point.
//! 2. [`PluginDescriptor::check_product_group`], on what `describe` returns.
//! 3. [`PluginDescriptor::check_schema_version`], for the data at hand.
//!
//! Each failure is a [`PluginRefusal`], and a plugin that is refused does not run.
//!
//! ## Module layout
//!
//! - `contract` — [`WIT`], [`ContractVersion`] and [`check_contract`].
//! - `descriptor` — [`PluginDescriptor`], [`SchemaVersionRange`].
//! - `context` — [`PluginContext`], what the host knows beside the data.
//! - `result` — [`PluginComplianceStatus`], [`PluginFinding`], [`PluginResult`].
//! - `error` — [`PluginError`], [`PluginFieldError`], [`PluginRefusal`].
//! - `plugin` — [`DppProductGroupPlugin`], the trait a plugin author implements,
//!   and [`PluginIdentity`], the fields its descriptor is built from.

mod context;
mod contract;
mod descriptor;
mod error;
mod plugin;
mod result;

pub use context::PluginContext;
pub use contract::{CONTRACT_INTERFACE, ContractVersion, WIT, check_contract};
pub use descriptor::{PluginDescriptor, SchemaVersionRange};
pub use error::{PluginError, PluginFieldError, PluginRefusal};
pub use plugin::{DppProductGroupPlugin, PluginIdentity, PluginInput};
pub use result::{
    METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, METRIC_REPAIRABILITY_INDEX,
    PluginComplianceStatus, PluginFinding, PluginResult,
};

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
