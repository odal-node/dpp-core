# Product group plugins

Wasm plugins that implement product-group-specific compliance logic for EU Digital
Product Passports. There is one plugin per **product group**, and all eleven are built
with `dpp-plugin-sdk`. `product-group-battery` is the reference implementation.

## Product group and product category

A **product group** is the EU delegated-act bucket a host dispatches on (`battery`,
`textile`, `steel` and so on). It selects both the schema version and the plugin. A
**product category** (`ev` or `portable` for batteries, `smartphone` for electronics) is
data inside the product group that a plugin may branch on; it is **never** a dispatch
key. One product group, one plugin, many product categories. See
`docs/architecture/DATA-MODEL.md` §3.4.

## What is where

| Directory | Holds |
|---|---|
| `product-groups/` | The plugins, one for each product group |
| `conformance/` | A small host that runs every compiled plugin, with nothing granted, on real documents: `just run-plugins`. It has a workspace of its own, because it needs a WebAssembly runtime and no plugin may depend on one |
| `examples/` | [Example plugins](examples/README.md), each a complete folder to copy |

## Build

```bash
rustup target add wasm32-unknown-unknown
just build-plugins
```

The plugins share one workspace (`plugins/Cargo.toml`), separate from the library
workspace because they compile to WebAssembly components. Cargo writes the artifacts to
`plugins/target/wasm32-unknown-unknown/release/product_group_<name>.wasm`. How a host locates and
loads them is up to that host; check its documentation for the file name it expects.

## Write a plugin

The shortest way is to copy [`examples/example-furniture`](examples/example-furniture), a complete
plugin with a rule of its own, and to run it with `just try-plugin`.

A plugin implements `DppProductGroupPlugin` from `dpp-plugin-traits` and calls
`export_plugin!` once, which makes the crate a component that exports the contract. You
write no interface code and handle no memory.

```rust
use dpp_plugin_sdk::{export_plugin, traits::*};

#[derive(Default)]
struct MyPlugin;

impl DppProductGroupPlugin for MyPlugin {
    fn plugin_identity(&self) -> PluginIdentity { /* product group key, name, version, licence, author */ }
    fn schema_version_range(&self) -> SchemaVersionRange { /* supported schema versions */ }
    fn validate_input(&self, input: &PluginInput, context: &PluginContext) -> Result<(), PluginError> { /* field checks */ }
    fn calculate_metrics(&self, input: &PluginInput, context: &PluginContext) -> Result<PluginResult, PluginError> { /* metrics */ }
}

export_plugin!(MyPlugin);
```

`context` is what the host knows and the data does not state: the date whose law governs the
product, and the schema version of the data.

**What a status may say.** `NonCompliant` means that a law which governs this product is broken,
and the result names each breach as a violation. `Compliant` means that nothing the law asks of
the product is open, which no plugin here can say today. Everything else is `NotAssessed`: a
figure no law limits, a law that applies later, or an exemption the data does not settle. What a
person should look at is then a warning. Data that cannot be true is refused in `validate_input`
and is no verdict.

**Inside this repository:** add `plugins/product-groups/product-group-<name>/`, copy
`product-group-battery/Cargo.toml` (it inherits version, edition, licence and
dependencies from the plugin workspace), and add the directory to `members` in
`plugins/Cargo.toml`. If the product group is new, add its manifest and its first schema
under `crates/dpp-domain/` as described in [CONTRIBUTING.md](../CONTRIBUTING.md).

**In your own repository:** create a `cdylib` crate and depend on `dpp-plugin-sdk` and
`serde_json` from crates.io:

```toml
[package]
name = "product-group-myname"
version = "0.1.0"
edition = "2024"
license = "Apache-2.0"
authors = ["Your organisation"]

[lib]
crate-type = ["cdylib"]

[dependencies]
dpp-plugin-sdk = "0.25.0"
serde_json     = "1"
```

Then select the linker that writes a component. It comes with Rust. In
`.cargo/config.toml`:

```toml
[target.wasm32-unknown-unknown]
linker = "wasm-component-ld"
```

Build with `cargo build --target wasm32-unknown-unknown --release`. A host loads nothing
else: without the linker setting the result is a plain module, and a WASI target makes a
component that asks for files, clocks and a terminal, which a plugin may not.

Plugins must stay free of I/O and async runtimes: no `tokio`, `reqwest`, `sqlx` or
similar anywhere in the dependency tree, including for tests.

## The contract

A plugin exports one typed interface, `odal:plugin/product-group`, and imports nothing. The
interface is in [`wit/plugin.wit`](../crates/dpp-plugin-traits/wit/plugin.wit), and
[PLUGIN-HOST.md](../docs/architecture/PLUGIN-HOST.md) says what a host does with it.

## Plugins in this directory

`product-group-aluminium`, `-battery`, `-construction`, `-detergent`, `-electronics`,
`-furniture`, `-mattress`, `-steel`, `-textile`, `-toy` and `-tyre`. Every one uses the
SDK.
