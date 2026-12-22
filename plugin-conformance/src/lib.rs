//! A host for the compiled product group plugins, as small as the contract allows.
//!
//! It grants a plugin nothing, asks what `dpp-plugin-traits` tells a host to ask
//! before it runs one, and starts a new instance for every call. The tests are in
//! `tests/`.

use std::path::{Path, PathBuf};

use dpp_plugin_traits::{ContractVersion, PluginRefusal, check_contract};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};

/// Bindings to the contract, generated from the interface file itself.
pub mod bindings {
    wasmtime::component::bindgen!({
        path: "../crates/dpp-plugin-traits/wit",
        world: "product-group-plugin",
    });
}

use bindings::ProductGroupPlugin;
use bindings::exports::odal::plugin::product_group::Guest;

/// The fuel one call may use. A plugin needs a small part of it.
pub const FUEL: u64 = 10_000_000;
/// The memory one instance may grow to, in bytes.
pub const MEMORY: usize = 16 * 1024 * 1024;
/// What may be copied out of a plugin in one answer, in bytes. The limit on memory does
/// not bound it, because a list can name the same text many times.
pub const ANSWER: usize = 256 * 1024;

/// The repository root.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The product groups that have a plugin directory, in order.
pub fn product_groups() -> Vec<String> {
    let dir = repository().join("plugins");
    let mut groups: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|entry| entry.expect("reading an entry of plugins/"))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_prefix("product-group-").map(str::to_owned)
        })
        .collect();
    groups.sort();
    assert!(!groups.is_empty(), "no plugins in {}", dir.display());
    groups
}

/// A compiled plugin that has not run yet.
pub struct Plugin {
    engine: Engine,
    component: Component,
}

impl Plugin {
    /// Read the compiled plugin of `product_group`.
    pub fn compiled(product_group: &str) -> Self {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).expect("a runtime with fuel metering");
        let path = repository()
            .join("plugins/target/wasm32-unknown-unknown/release")
            .join(format!("product_group_{product_group}.wasm"));
        let component = Component::from_file(&engine, &path).unwrap_or_else(|e| {
            panic!(
                "{} is not a component: {e:#}\nBuild the plugins first: just build-plugins",
                path.display()
            )
        });
        Self { engine, component }
    }

    /// Ask what a host asks before it runs a plugin.
    pub fn contract(&self) -> Result<ContractVersion, PluginRefusal> {
        let names = self.component.component_type();
        check_contract(
            names.imports(&self.engine).map(|(name, _)| name),
            names.exports(&self.engine).map(|(name, _)| name),
        )
    }

    /// Start a new instance with nothing granted, make one call, and return its
    /// answer with the fuel it used.
    ///
    /// The error is the runtime's: the plugin panicked or ran out of what it may use.
    pub fn call<T>(
        &self,
        call: impl FnOnce(&Guest, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
    ) -> wasmtime::Result<(T, u64)> {
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).build();
        let mut store = Store::new(&self.engine, limits);
        store.limiter(|limits| limits);
        store.set_fuel(FUEL)?;
        store.set_hostcall_fuel(ANSWER);
        let plugin = ProductGroupPlugin::instantiate(
            &mut store,
            &self.component,
            &Linker::new(&self.engine),
        )?;
        let answer = call(plugin.odal_plugin_product_group(), &mut store)?;
        let used = FUEL - store.get_fuel()?;
        Ok((answer, used))
    }
}
