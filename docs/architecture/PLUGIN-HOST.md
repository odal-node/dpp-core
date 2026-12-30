# Wasm plugin system

Product-group compliance logic runs as WebAssembly components. This document covers the
contract between a plugin and its host (defined in `dpp-plugin-traits`), how to build
plugins, and how compliance dispatch works.

---

## 1. Architecture

The plugin system has three layers:

- **`dpp-plugin-traits`:** the contract: the interface file, the same types in Rust
  (`PluginDescriptor`, `PluginContext`, `PluginResult`, `PluginError`), the
  `DppProductGroupPlugin` trait, and the checks a host makes before it runs a plugin.
- **`dpp-plugin-sdk`:** the SDK plugin authors depend on. A plugin implements
  `DppProductGroupPlugin` and calls `export_plugin!(MyPlugin)` once, which makes the crate a
  component that exports the contract.
- **`PluginHost`:** the port trait in `dpp_domain::ports` that a runtime host implements to
  load and run plugins. This library ships no implementation; yours lives in your
  application.

In this document, **the host** means whatever program implements `PluginHost` and runs the
plugins.

> **Dispatch is by product group, never by product category.** The host selects a plugin
> from the `ProductGroup` of the passport data. A product category (battery `portable`
> or `ev`, electronics `smartphone`) is data the plugin may branch on internally; it never
> changes which plugin runs. See [DATA-MODEL.md](DATA-MODEL.md) §3.4.

```text
ComplianceRegistry::compute(product_group_key, data, law_in_force_on)
    |
    +-- has plugin? --> PluginHost::compute(product_group_key, data, law_in_force_on)
    |                       |
    |                       +-- product data and context in
    |                       +-- calculate-metrics
    |                       +-- assessment out
    |
    +-- no plugin --> PassthroughNoValidation
```

### Determination path

`ComplianceRegistry` is the **determination port**, the extension point for compliance
logic. Its implementations do different jobs:

| Implementation | Where | Role |
|---|---|---|
| `PassthroughRegistry` | this library | Computes nothing and reports `PassthroughNoValidation` for every product group. The default that needs no infrastructure |
| Plugin-backed registry | a host application | Delegates to `PluginHost` and the Wasm product group plugins. **The standard open determination path** |
| Any other implementation | a host application | For example, calculators from `dpp-calc` wired in by your application |

A computed determination passes through `gate_determination(in_force, …)`, where
`in_force` is whether `InstrumentCatalog::determinable_for(product_group)` returns any
(act, binding) pair. Record that act with the determination. The gate means a
**provisional** product group can never produce a binding `Compliant` or
`NonCompliant`; it is downgraded to `NotAssessed`.

**Validation is independent of all this.** `validate_product_group_data` (JSON Schema
through the registry plus the cross-field rules in `dpp-rules`) runs in the library with
no Wasm host. An application that disables plugins still gets full structural and
cross-field validation and only gives up a *computed determination*. A determination path
without Wasm is intentionally not offered: it would bring closed per-group logic back into
the library.

### Emitting findings

Besides metrics and status, a plugin's `calculate_metrics` returns two finding lists on
`PluginResult`:

- `violations`: **binding**. The host blocks publish when an in-force act reaches the
  product group (`InstrumentCatalog::determinable_for` returns a pair) and `violations`
  is non-empty. Whether the act also requires a passport does not enter into it.
- `warnings`: **advisory or experimental**. Shown on the determination but never blocking
  (for example, a recycled-content target that is not yet in force).

The plugin produces them by calling the shared rules the SDK re-exports as
`dpp_plugin_sdk::rules` (`dpp-rules`). The host maps each `PluginFinding` to a
`ComplianceFinding` on the core `ComplianceResult`, attaches
it to the passport with `Passport::attach_compliance_result` (`compliance_result`, part of
the signed payload), which binds it to the `productGroupData` it was computed over, and
gates publish on it.

`product-group-battery` is the reference. It scopes the recycled-content minimums of Art. 8 of
Regulation (EU) 2023/1542 to the declared chemistry, and the day the battery was placed on the
market decides what a shortfall is: a **violation** when the minimum binds that battery (from
18 August 2031, or 2036), and a **warning** when it does not. Data-integrity
contradictions, such as cobalt declared on an LFP cell or an inverted operating
temperature range, are hard **validation** errors raised in the core `cross_field_errors`.

**Recipe for adding a determination to a product group:** in that group's plugin
`calculate_metrics`, call the relevant `dpp_plugin_sdk::rules::<product group>` checks, push
`PluginFinding`s onto `warnings` (not yet in force, or advisory) or `violations` (binding
and in force), state `NonCompliant` when there is a violation, and rebuild the `.wasm`. No host change is needed: the host routes by
product group, then stores and gates the result.

---

## 2. The contract

A plugin is a WebAssembly **component**. It exports one typed interface and imports
nothing. The interface is written in WIT, the interface language of the component model,
in [`wit/plugin.wit`](../../crates/dpp-plugin-traits/wit/plugin.wit), and
`dpp_plugin_traits::WIT` holds the same text:

| Function | Takes | Returns |
|---|---|---|
| `describe` | nothing | who the plugin is, the product group it serves, the schema versions it accepts |
| `validate` | product data, context | nothing, or every field that is wrong |
| `calculate-metrics` | product data, context | an assessment: status, metrics, violations, warnings |

Product data is JSON text, because the product group's JSON schema is what defines its
shape. Everything else is typed, so a host reads fields and not text.

**The context** is what the host knows and the data does not state: the date whose law
governs the product, and the schema version the data is written in. It comes beside the data and
never inside it, so the data a plugin is given is the data a passport holds. A host that does
not know the date says so. It never puts today's date in its place.

Whether a passport is owed is not in the context. A plugin says what the law makes of a product,
and that does not turn on the passport. Whether a violation stops a publication is the host's to
decide.

Product data may state the date as well. A plugin that reads both refuses data where they
differ, because the date decides which law applies.

### Before a plugin runs

A host asks these questions in this order, and a plugin that fails one does not run. Each
answer is a `PluginRefusal` that says why.

1. **`check_contract(imports, exports)`**, on the names the compiled component states. It
   refuses a plugin that imports anything, one that does not export the contract, one
   built for a version of the contract the host does not speak, and one that exports it
   twice in the host's major version. The version is part of the exported name
   (`odal:plugin/product-group@2.0.0`), so this needs no answer from the plugin: none of
   its code has run yet.
2. **`PluginDescriptor::check_product_group`**, on what `describe` returns. A file under the
   wrong name would otherwise judge one kind of product by the rules of another.
3. **`PluginDescriptor::check_schema_version`**, for the data at hand. This is what makes
   `VersionedSchemaRegistry` enforceable at the plugin boundary. A plugin built with the SDK
   also refuses such data itself, with `unsupported-schema-version`.

On the way back, a host refuses a result

- with a metric that is not a finite number (`PluginResult::non_finite_metric`);
- with one metric name twice, which has to be seen before the list becomes a map;
- whose status and violations disagree (`PluginResult::status_matches_violations`). A product is
  non-compliant when a violation is named, and only then.

The SDK sends none of these, but the interface could carry them, and a host also runs plugins it
did not build.

A host records which plugin made an assessment, and its version, for example as
`product-group-battery@0.26.0` in `ComplianceResult::ruleset_version`. A verdict is kept with the
passport for years, and a later version of the plugin may come to another one.

### Versions of the contract

The runtime compares every type field by field when it connects a plugin, so any change to
what the interface declares breaks every plugin built before it. That sets the rule: within
a major version the interface does not change at all, a minor version may add **another**
interface beside it, and a patch only corrects the text of the file. A host runs plugins of
its own major version whose minor version is no newer than its own.

A plugin built for the contract before 2.0 is a plain Wasm module and not a component, so a
runtime refuses to load it. Rebuild it with the current SDK.

### Writing a host

Generate the bindings from the WIT file. Most generators read a file, so keep a copy in your
repository and assert in a test that it equals `dpp_plugin_traits::WIT`. Give the linker
nothing to link: a plugin that needs something then fails to start, even if the check above
was forgotten.

[`plugins/conformance/`](../../plugins/conformance) is such a host, as small as the contract
allows.

---

## 3. Available plugins

All eleven plugins use the SDK (`dpp-plugin-sdk` and `export_plugin!`):

| Plugin | Product group |
|---|---|
| `product-group-battery` | battery (the reference implementation) |
| `product-group-textile` | textile |
| `product-group-steel` | steel |
| `product-group-electronics`, `-construction`, `-tyre`, `-toy`, `-aluminium`, `-furniture`, `-mattress`, `-detergent` | the group of the same name |

Schema versions are not listed here: several groups are past v1.0.0, and a list went stale
the first time one moved. A plugin validates against whatever versions its product group
has registered in `dpp_domain::schemas::embedded`, which is the authority, and declares the
range it accepts.

Eleven product groups, eleven plugins. `mattress` was split out of `furniture` because the ESPR working plan makes mattresses a separate product
group. Furniture's plugin cannot serve it (it requires a `productType` a mattress payload
does not carry), so mattress has its own plugin, with furniture's checks minus that field.

---

## 4. Building plugins

```bash
rustup target add wasm32-unknown-unknown
just build-plugins
```

The target has no operating system behind it, which is why the result imports nothing. The
linker that turns it into a component is `wasm-component-ld`. It comes with Rust, and
`plugins/.cargo/config.toml` selects it.

The plugins share one workspace, `plugins/Cargo.toml`, separate from the library
workspace. To build one plugin:

```bash
just build-plugin battery
```

Both recipes run `scripts/build-plugin.sh`, which keeps the folders of your machine out of the
result. `cargo build --target wasm32-unknown-unknown --release` in the plugin's folder works too,
and writes them into it, because a panic message names its source file by its full path.

Output: `plugins/target/wasm32-unknown-unknown/release/product_group_battery.wasm`. The release
profile strips symbols and optimises for size; aim for under 2 MB per plugin.

---

## 5. Writing a new plugin

[`plugins/examples/example-furniture`](../../plugins/examples/example-furniture) is a complete plugin
to copy, and its README says what to change. For a plugin in this repository:

1. Create `plugins/product-groups/product-group-<name>/` with a copy of
   `plugins/product-groups/product-group-battery/Cargo.toml` (it inherits version, edition, licence and
   dependencies from the plugin workspace), and add the directory to `members` in
   `plugins/Cargo.toml`.
2. Define a unit struct, implement `DppProductGroupPlugin` (`plugin_identity`,
   `schema_version_range`, `validate_input`, `calculate_metrics`),
   and call `export_plugin!(MyPlugin)` once. The descriptor a host reads is built from the
   first two.
3. Declare the schema versions `validate_input` accepts in `schema_version_range`. A host
   does not send data in any other.
4. For a new product group, add its manifest and first schema under `crates/dpp-domain/`
   as [CONTRIBUTING.md §6](../../CONTRIBUTING.md#6-changing-a-schema) describes.
5. Add unit tests for the trait implementation. They run on your own machine with
   `cargo test`.
6. Run `just run-plugins`. It loads each compiled plugin in a runtime with nothing granted
   and gives it the frozen documents of every schema version, and one that states every field.
   A plugin that asks for something, serves another product group than its name says, declares
   versions it does not accept, or misreads an optional field fails there.

To see what one compiled plugin answers, yours included, give it the data of a product:

```bash
just try-plugin <plugin.wasm> <data.json> [YYYY-MM-DD]
```

The plugin receives the product group data parsed from JSON, validates the regulatory
fields, runs the compliance calculations, and returns a `PluginResult`. It is deterministic:
the same data and context give the same answer. `SystemTime::now()` and `Instant::now()`
panic in a plugin, because an assessment depends on the date in the context and never on the
day it is made.

---

## 6. Security model

A plugin imports nothing, so there is nothing a host has to deny it. Without an import a
component can reach neither files, network, clock, random numbers nor a log. It gets its
input, uses memory and processor time, and returns an answer.

| What a plugin could use | How it is limited |
|---|---|
| Files, network, clock, random numbers, environment, threads | Not reachable. `check_contract` refuses a plugin that asks for any of them |
| Processor time | The host sets a limit, for example by fuel metering |
| Memory | The host sets a limit on the size of a memory and of a table, and on how many of each there may be |
| The size of an answer | The host sets a limit on what is copied out of the plugin |

This library ships no host, so the three limits in the lower rows are yours to set, and to
set before you start a plugin. Starting it can already run its code, and `check_contract`
reads names only: a runtime may find out that a type behind a name is wrong after that.

A limit on the size of a memory is not enough by itself. A component may hold many memories,
and a runtime holds each to that size separately: with 16 MiB set and no limit on their
number, a test component of 257 bytes made its host use 650 MiB. A plugin built with the SDK
has one. In Wasmtime, `StoreLimitsBuilder` sets the sizes and the numbers.

The limit on memory does not bound an answer either: a list can name the same text many
times, and each one is copied. A runtime has a setting of its own for that
(`Store::set_hostcall_fuel` in Wasmtime, 128 MiB unless you set it), and an assessment needs a
few kilobytes.

It is the runtime that enforces all of this, so run a version that still gets security
fixes. Faults that let a plugin past a limit are found and fixed there.

Use a new instance for each call. A plugin then cannot carry anything from one operator's
data to the next.

Every text a plugin returns is untrusted input, its own name and its messages included.
Escape it before it goes into a log or onto a page.

A plugin that panics ends its call with a trap and no message. Treat that as a failed
assessment, never as one that found nothing.

---

## 7. Signed plugins

A `.wasm` file is code a host will run, so a host should verify a detached Ed25519
signature over it, made with a plugin signing key the operator trusts, before compiling it.
This library defines no signature format and does no verification: signing, key
distribution and the refusal policy belong to the host.
