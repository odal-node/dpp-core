# dpp-plugin-sdk

[![crates.io](https://img.shields.io/crates/v/dpp-plugin-sdk.svg)](https://crates.io/crates/dpp-plugin-sdk)
[![docs.rs](https://img.shields.io/docsrs/dpp-plugin-sdk)](https://docs.rs/dpp-plugin-sdk)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

SDK for writing product group plugins as WebAssembly components. Part of
[dpp-core](https://github.com/odal-node/dpp-core) by [Odal Node](https://odal-node.io).

One `export_plugin!` call makes a crate a component that exports the plugin contract. The
crate also provides a field `Validator` and re-exports the
`dpp-rules` implementations, so a plugin applies the same rules as `dpp-domain`.

## When to use this crate

- You write a product group plugin. You implement one trait, write no interface code and
  handle no memory.
- You need the same `dpp_rules` implementations `dpp-domain` uses.

## Example

```rust
use dpp_plugin_sdk::traits::*;
use dpp_plugin_sdk::validate::Validator;

#[derive(Default)]
struct BatteryPlugin;

impl DppProductGroupPlugin for BatteryPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        todo!("product group key, name and version, and whose plugin it is")
    }
    fn schema_version_range(&self) -> SchemaVersionRange {
        todo!("the schema versions this plugin accepts")
    }
    fn validate_input(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<(), PluginError> {
        // `Validator` collects every failure rather than stopping at the first,
        // so a manufacturer sees the whole form's problems in one response.
        //
        // `require_product_identifier` picks which field to check from the
        // declared EN 18219 clause 5 scheme. Do NOT use `require_gtin` here: it
        // reads a flat top-level `gtin`, which product group data does not
        // carry. The GTIN lives inside `productIdentifier`, and only under
        // scheme 1. Schemes 2 and 3 have no GTIN at all.
        Validator::new(input)
            .require_product_identifier("productIdentifier")
            .require_non_empty_array("batteryChemistry")
            .require_positive("nominalVoltageV")
            .finish()
    }
    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        todo!("compliance determination")
    }
}

// Exactly once, at the crate root:
dpp_plugin_sdk::export_plugin!(BatteryPlugin);
```

## Building

A plugin is a `cdylib` crate. Without that crate type the build succeeds and writes no
`.wasm` file. In the plugin's `Cargo.toml`:

```toml
[lib]
crate-type = ["cdylib"]

[dependencies]
dpp-plugin-sdk = "0.26.0"
serde_json     = "1"
```

Compile for `wasm32-unknown-unknown` with the linker that writes a component, which comes
with Rust. In the plugin's `.cargo/config.toml`:

```toml
[target.wasm32-unknown-unknown]
linker = "wasm-component-ld"
```

Then build:

```sh
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown --release
```

The result imports nothing, which the contract requires. A WASI target makes a component
that asks for files, clocks and a terminal it never uses, and a host refuses it.

## Checks

`require_gtin` is still correct for a bare GS1 field, and `require_product_identifier`
applies the same check to the scheme 1 branch. An unrecognised scheme is refused rather than skipped,
because an unmapped scheme string is where an invented identifier would otherwise pass
unexamined.

[`plugins/product-groups/product-group-battery`](https://github.com/odal-node/dpp-core/tree/main/plugins/product-groups/product-group-battery)
is the reference implementation. Read it before you write a new plugin.

## Relationship to other crates

| Crate | Role |
|---|---|
| `dpp-plugin-traits` | Defines the contract: the interface file, `DppProductGroupPlugin` and the types it uses |
| `dpp-rules` | Re-exported rule implementations, so plugins share the rules `dpp-domain` applies |

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
