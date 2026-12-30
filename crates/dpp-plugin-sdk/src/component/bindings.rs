//! Bindings to the contract, generated from `wit/plugin.wit`.
//!
//! Public only because the code `export_plugin!` writes into a plugin's own crate
//! refers to it. Nothing here is part of this crate's interface.
#![allow(
    missing_docs,
    clippy::all,
    clippy::pedantic,
    clippy::mem_forget,
    reason = "`wit_bindgen` writes this code, and forgets memory that goes over to the other side"
)]

wit_bindgen::generate!({
    path: "wit",
    world: "product-group-plugin",
    pub_export_macro: true,
    default_bindings_module: "dpp_plugin_sdk::component::bindings",
});
