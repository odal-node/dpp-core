//! A host for the compiled product group plugins, as small as the contract allows.
//!
//! It grants a plugin nothing, asks what `dpp-plugin-traits` tells a host to ask
//! before it runs one, and starts a new instance for every call. The tests are in
//! `tests/`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use dpp_plugin_traits::{PluginDescriptor, PluginRefusal, SchemaVersionRange, check_contract};
use wasmtime::component::{Component, Linker};
use wasmtime::{Config, Engine, Store, StoreLimits, StoreLimitsBuilder};

/// Bindings to the contract, generated from the interface file itself.
pub mod bindings {
    wasmtime::component::bindgen!({
        path: "../../crates/dpp-plugin-traits/wit",
        world: "product-group-plugin",
    });
}

use bindings::ProductGroupPlugin;
use bindings::exports::odal::plugin::product_group::{
    Assessment, ComplianceStatus, Context, Descriptor, Guest, PluginError,
};

/// The fuel one call may use. A plugin needs a small part of it.
pub const FUEL: u64 = 10_000_000;
/// The memory a plugin may use, in bytes. It gets one memory: a runtime holds each to
/// this size by itself, so several would add up.
pub const MEMORY: usize = 16 * 1024 * 1024;
/// The entries one table may have. A table is host memory that [`MEMORY`] leaves out.
pub const TABLE_ENTRIES: usize = 10_000;
/// The tables, and the core instances, one plugin may have.
pub const PARTS: usize = 10;
/// What may be copied out of a plugin in one answer, in bytes. The limit on memory does
/// not bound it, because a list can name the same text many times.
pub const ANSWER: usize = 256 * 1024;

/// The repository root.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The product groups that have a plugin directory, in order.
pub fn product_groups() -> Vec<String> {
    let dir = repository().join("plugins/product-groups");
    let mut groups: Vec<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("reading {}: {e}", dir.display()))
        .map(|entry| entry.expect("reading an entry of plugins/product-groups/"))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.strip_prefix("product-group-").map(str::to_owned)
        })
        .collect();
    groups.sort();
    assert!(!groups.is_empty(), "no plugins in {}", dir.display());
    groups
}

/// The file a plugin of `product_group` is compiled to.
pub fn compiled(product_group: &str) -> PathBuf {
    repository()
        .join("plugins/target/wasm32-unknown-unknown/release")
        .join(format!("product_group_{product_group}.wasm"))
}

/// A compiled plugin this host has agreed to run.
pub struct Plugin {
    engine: Engine,
    component: Component,
    /// What the plugin says about itself.
    pub descriptor: PluginDescriptor,
}

impl Plugin {
    /// Load the plugin in `file` for `product_group`, or say why this host does not
    /// run it. No product data reaches a plugin that is refused here.
    pub fn load(file: &Path, product_group: &str) -> Result<Self, PluginRefusal> {
        let mut config = Config::new();
        config.consume_fuel(true);
        let engine = Engine::new(&config).expect("a runtime with fuel metering");
        let component = Component::from_file(&engine, file).unwrap_or_else(|e| {
            panic!(
                "{} is not a component: {e:#}\nBuild the plugins first: just build-plugins",
                file.display()
            )
        });
        let names = component.component_type();
        check_contract(
            names.imports(&engine).map(|(name, _)| name),
            names.exports(&engine).map(|(name, _)| name),
        )?;
        let (stated, _) = run(&engine, &component, |guest, store| {
            guest.call_describe(store)
        })
        .expect("describe answers");
        let descriptor = descriptor(stated);
        descriptor.check_product_group(product_group)?;
        Ok(Self {
            engine,
            component,
            descriptor,
        })
    }

    /// Start a new instance with nothing granted, make one call, and return its
    /// answer with the fuel it used.
    ///
    /// The error is the runtime's: the plugin panicked or ran out of what it may use.
    pub fn call<T>(
        &self,
        call: impl FnOnce(&Guest, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
    ) -> wasmtime::Result<(T, u64)> {
        run(&self.engine, &self.component, call)
    }

    /// Assess `data`, as [`Self::call`] makes a call.
    ///
    /// It fails as well when this host refuses the assessment.
    pub fn assess(
        &self,
        data: &str,
        context: &Context,
    ) -> wasmtime::Result<(Result<Assessment, PluginError>, u64)> {
        let (answer, used) =
            self.call(|guest, store| guest.call_calculate_metrics(store, data, context))?;
        if let Ok(assessment) = &answer
            && let Some(why) = refusal(assessment)
        {
            return Err(wasmtime::Error::msg(why));
        }
        Ok((answer, used))
    }
}

/// Why this host refuses an assessment, if it does: a metric that is not finite or has
/// the name of an earlier one, or a status its violations do not bear out.
///
/// This takes the metrics as the plugin sent them. A map would already have dropped one
/// of two values.
pub fn refusal(assessment: &Assessment) -> Option<String> {
    let mut names = BTreeSet::new();
    let unusable = assessment
        .metrics
        .iter()
        .find(|metric| !metric.value.is_finite() || !names.insert(&metric.name));
    if let Some(metric) = unusable {
        let name = &metric.name;
        return Some(format!(
            "the metric '{name}' is repeated or is not a finite number"
        ));
    }
    let non_compliant = assessment.status == ComplianceStatus::NonCompliant;
    let named = assessment.violations.len();
    (non_compliant == (named == 0)).then(|| {
        format!(
            "the status is {:?} and {named} violations are named",
            assessment.status
        )
    })
}

fn run<T>(
    engine: &Engine,
    component: &Component,
    call: impl FnOnce(&Guest, &mut Store<StoreLimits>) -> wasmtime::Result<T>,
) -> wasmtime::Result<(T, u64)> {
    let limits = StoreLimitsBuilder::new()
        .memory_size(MEMORY)
        .memories(1)
        .table_elements(TABLE_ENTRIES)
        .tables(PARTS)
        .instances(PARTS)
        .build();
    let mut store = Store::new(engine, limits);
    store.limiter(|limits| limits);
    store.set_fuel(FUEL)?;
    store.set_hostcall_fuel(ANSWER);
    let plugin = ProductGroupPlugin::instantiate(&mut store, component, &Linker::new(engine))?;
    let answer = call(plugin.odal_plugin_product_group(), &mut store)?;
    let used = FUEL - store.get_fuel()?;
    Ok((answer, used))
}

fn descriptor(stated: Descriptor) -> PluginDescriptor {
    PluginDescriptor {
        product_group: stated.product_group,
        name: stated.name,
        version: stated.version,
        description: stated.description,
        license: stated.license,
        author: stated.author,
        homepage: stated.homepage,
        schemas: stated
            .schemas
            .into_iter()
            .map(|range| SchemaVersionRange {
                min_version: range.min_version,
                max_version: range.max_version,
            })
            .collect(),
    }
}
