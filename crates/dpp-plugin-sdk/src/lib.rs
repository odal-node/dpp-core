//! SDK for writing product group plugins.
//!
//! A plugin author implements [`DppProductGroupPlugin`](traits::DppProductGroupPlugin)
//! and invokes [`export_plugin!`] once. The macro makes the crate a WebAssembly
//! component that exports the contract in `dpp-plugin-traits`. The author writes no
//! interface code and handles no memory.
//!
//! ## Building
//!
//! A plugin is a crate with `crate-type = ["cdylib"]` under `[lib]` in its `Cargo.toml`.
//! Without it the build succeeds and writes no `.wasm` file. Build with
//! `cargo build --target wasm32-unknown-unknown --release`, linked with
//! `wasm-component-ld`, which comes with Rust. In the plugin's `.cargo/config.toml`:
//!
//! ```toml
//! [target.wasm32-unknown-unknown]
//! linker = "wasm-component-ld"
//! ```
//!
//! That target has no operating system behind it, so the finished component imports
//! nothing, which the contract requires. A WASI target compiles too, and its
//! standard library makes the component import files, clocks and a terminal it never
//! uses, so a host refuses it. Without the linker setting the result is a plain
//! module and not a component, which a host cannot load either.
//!
//! On this target `SystemTime::now()` and `Instant::now()` panic. That is meant: an
//! assessment depends on the data and the context, never on when it is made.
//!
//! ## Module layout
//!
//! - [`component`] — the contract, answered from an author's implementation.
//! - [`validate`] — shared field-validation helpers.

/// Re-export of the contract, so plugins need only one dependency.
pub use dpp_plugin_traits as traits;

/// Re-export of the shared cross-field regulatory rules ([`dpp_rules`]), so a
/// plugin uses the same rule implementation as `dpp-domain` rather than
/// reimplementing it.
pub use dpp_rules as rules;

pub mod component;
pub mod validate;

pub use dpp_plugin_traits::{
    METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, METRIC_REPAIRABILITY_INDEX,
    PluginComplianceStatus,
};

/// Make this crate a product group plugin.
///
/// `$plugin` must implement [`DppProductGroupPlugin`](traits::DppProductGroupPlugin)
/// and [`Default`]: a plugin holds no state, so a value is made for each call.
/// Invoke once, at the crate root:
///
/// ```ignore
/// use dpp_plugin_sdk::{export_plugin, traits::*};
///
/// #[derive(Default)]
/// struct BatteryPlugin;
/// impl DppProductGroupPlugin for BatteryPlugin { /* ... */ }
///
/// export_plugin!(BatteryPlugin);
/// ```
#[macro_export]
macro_rules! export_plugin {
    ($plugin:ty) => {
        const _: () = {
            type Exported = $crate::component::ExportedPlugin<$plugin>;
            $crate::component::bindings::export!(
                Exported with_types_in $crate::component::bindings
            );
        };
    };
}

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
