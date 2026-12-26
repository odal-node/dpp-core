# Example: furniture with a rule of your own

A complete plugin in one file, [`src/lib.rs`](src/lib.rs). It says who it is, refuses furniture
data that is wrong, and adds one rule of the company that made it: 30 % recycled content or
more.

The rule is invented, and no law asks for it. That is why it gives a **warning**. A
**violation** says that a law which governs the product is broken, and a host may stop the
product's passport because of one.

## Try it

From the root of this repository:

```bash
rustup target add wasm32-unknown-unknown
just build-plugins example
just try-plugin plugins/target/wasm32-unknown-unknown/release/example_furniture.wasm \
    plugins/examples/example-furniture/chair.json
```

The second command runs the compiled plugin as a host does, with nothing granted. The chair in
[`chair.json`](chair.json) has 20 % recycled content:

```text
Example furniture plugin 0.1.0 by Example GmbH
  status     not assessed
  metric     recycled_content_pct = 20
  warning    /recycledContentPct: The recycled content is 20 %. We ask for 30 % or more.
```

Change the chair and run it again. With 30 the warning is gone. With a `productType` of
`throne` the plugin refuses the data and names the field.

`cargo test` in this folder runs the tests in [`src/tests/`](src/tests/assessment.rs), which need
no WebAssembly.

## Make it yours

1. Copy this folder to a place of your own.
2. In `Cargo.toml`, take `dpp-plugin-sdk` from crates.io in place of the path. The
   [README of the plugins](../../README.md#write-a-plugin) has the line.
3. In `Cargo.toml`, write who you are: `name`, `authors` and `homepage`. Give the plugin a name
   in `src/lib.rs` as well.
4. Write your rule in `calculate_metrics`, and change the tests with it.
5. Run `rustup target add wasm32-unknown-unknown` once more in your folder. This repository has
   a Rust version of its own, and a target is added to one version only.
6. `cargo build --target wasm32-unknown-unknown --release` writes the plugin below `target/`.
   `just try-plugin` in this repository takes it from there.

A host runs one plugin for a product group. Yours takes the place of
[`product-group-furniture`](../../product-groups/product-group-furniture), so it has to check
the whole of the data, as this one does.

## Where to read on

| You want | Read |
|---|---|
| A rule of a law, which starts on a date | [`product-group-toy`](../../product-groups/product-group-toy/src/lib.rs) |
| A check of your own over a list | [`product-group-textile`](../../product-groups/product-group-textile/src/fibre_composition/check.rs) |
| Everything a plugin can do | [`product-group-battery`](../../product-groups/product-group-battery/src/lib.rs), the reference implementation |
| What a host does with a plugin | [PLUGIN-HOST.md](../../../docs/architecture/PLUGIN-HOST.md) |
