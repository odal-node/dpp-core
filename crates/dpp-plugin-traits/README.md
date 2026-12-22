# dpp-plugin-traits

[![crates.io](https://img.shields.io/crates/v/dpp-plugin-traits.svg)](https://crates.io/crates/dpp-plugin-traits)
[![docs.rs](https://img.shields.io/docsrs/dpp-plugin-traits)](https://docs.rs/dpp-plugin-traits)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

The contract between product group plugins and the host that runs them, in EU Digital
Product Passport systems. Part of [dpp-core](https://github.com/odal-node/dpp-core) by
[Odal Node](https://odal-node.io).

A plugin is a WebAssembly component that exports one typed interface and imports nothing.
This crate holds that interface as a file (`wit/plugin.wit`, also `dpp_plugin_traits::WIT`),
the same types in Rust, and the checks a host makes before it runs a plugin. It holds no
business logic.

## When to use this crate

- You write a product group plugin and need the `DppProductGroupPlugin` trait. Most authors
  depend on `dpp-plugin-sdk`, which re-exports this crate.
- You build a host that runs product group plugins and need the interface file, the checks
  and the types.

## Example

```rust
use dpp_plugin_traits::{
    DppProductGroupPlugin, PluginContext, PluginError, PluginIdentity, PluginInput, PluginResult,
    SchemaVersionRange,
};
use serde_json::Value;

struct BatteryPlugin;

impl DppProductGroupPlugin for BatteryPlugin {
    // What a host reads about a plugin is built from these two.
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "battery",
            name: "Odal Node Battery Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU Battery Regulation 2023/1542 structural validation",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "2.7.0".into(),
            max_version: "2.12.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<(), PluginError> {
        // product-group-specific validation logic
        Ok(())
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        // product-group-specific compliance metrics
        todo!()
    }

    fn generate_passport(
        &self,
        input: PluginInput,
        context: &PluginContext,
    ) -> Result<Value, PluginError> {
        Ok(input)
    }
}
```

A host asks whether it may run a component before any of the component's code runs:

```rust
use dpp_plugin_traits::{PluginRefusal, check_contract};

// The names a compiled component states, as a runtime reads them from the file.
let imports: [&str; 0] = [];
let exports = ["odal:plugin/product-group@2.0.0"];
assert!(check_contract(imports, exports).is_ok());

// One that asks for anything is refused.
assert!(matches!(
    check_contract(["wasi:cli/stderr@0.3.0"], exports),
    Err(PluginRefusal::Imports(_))
));
```

## Relationship to other crates

This crate has **no workspace dependencies**, so plugin authors get a small, stable
dependency. `dpp-plugin-sdk` makes a component of an implementation.

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
