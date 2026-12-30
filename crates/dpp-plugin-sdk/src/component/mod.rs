//! A plugin as a WebAssembly component: the generated bindings to the contract, and
//! [`ExportedPlugin`], which answers them from a
//! [`DppProductGroupPlugin`](dpp_plugin_traits::DppProductGroupPlugin).

#[doc(hidden)]
pub mod bindings;
mod convert;
mod exported_plugin;
#[cfg(test)]
mod tests;

pub use exported_plugin::*;
