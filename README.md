# dpp-core

An open-source Rust library for EU Digital Product Passports (DPPs), under the
Apache License 2.0. It holds the passport data model, versioned JSON Schemas per
product group, regulatory validation rules, Ed25519 and ECDSA signing with JWS and
COSE, JAdES baseline-signature construction, W3C Verifiable Credentials, product
identifiers under three EN 18219 schemes (GS1, identification link, DID) with GS1
Digital Link parsing and building, and Asset Administration Shell export. It is
stateless: no database, no HTTP server, no network I/O.

[![crates.io](https://img.shields.io/crates/v/dpp-domain.svg)](https://crates.io/crates/dpp-domain)
[![docs.rs](https://img.shields.io/docsrs/dpp-domain)](https://docs.rs/dpp-domain)
[![CI](https://github.com/odal-node/dpp-core/actions/workflows/ci.yml/badge.svg)](https://github.com/odal-node/dpp-core/actions/workflows/ci.yml)
[![Advisories](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/advisories.yml?branch=main&label=advisories)](https://github.com/odal-node/dpp-core/actions/workflows/advisories.yml)
[![Fuzzing](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/fuzz.yml?branch=main&label=fuzzing)](https://github.com/odal-node/dpp-core/actions/workflows/fuzz.yml)
[![wasm32 build](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/wasm-build.yml?branch=main&label=wasm32%20build&logo=webassembly)](https://github.com/odal-node/dpp-core/actions/workflows/wasm-build.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fodal-node%2Fdpp-core%2Fmain%2FCargo.toml&query=%24.workspace.package%5B'rust-version'%5D&label=MSRV&prefix=Rust%20&logo=rust)](Cargo.toml)
[![Docs](https://img.shields.io/badge/docs-docs.odal--node.io-blue)](https://docs.odal-node.io/core/overview/)
[![Status: alpha, pre-production](https://img.shields.io/badge/status-alpha%2C%20pre--production-yellow)](#dpp-core)

Checked in CI against independent implementations of the standards it follows:

[![GS1 Digital Link syntax](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/gs1-oracle.yml?branch=main&label=GS1%20Digital%20Link%20syntax)](https://github.com/odal-node/dpp-core/actions/workflows/gs1-oracle.yml)
[![W3C DID test suite](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/did-oracle.yml?branch=main&label=W3C%20DID%20test%20suite)](https://github.com/odal-node/dpp-core/actions/workflows/did-oracle.yml)
[![JSON-LD 1.1](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/jsonld-oracle.yml?branch=main&label=JSON-LD%201.1)](https://github.com/odal-node/dpp-core/actions/workflows/jsonld-oracle.yml)
[![SD-JWT](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/sdjwt-oracle.yml?branch=main&label=SD-JWT)](https://github.com/odal-node/dpp-core/actions/workflows/sdjwt-oracle.yml)
[![JAdES (EU DSS)](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/jades-oracle.yml?branch=main&label=JAdES%20%28EU%20DSS%29)](https://github.com/odal-node/dpp-core/actions/workflows/jades-oracle.yml)
[![AAS (IDTA)](https://img.shields.io/github/actions/workflow/status/odal-node/dpp-core/aas-oracle.yml?branch=main&label=AAS%20%28IDTA%29)](https://github.com/odal-node/dpp-core/actions/workflows/aas-oracle.yml)

The [credits](https://github.com/odal-node/.github/blob/main/CREDITS.md) name the people and
projects behind these checks, and those whose schemas and test vectors this repository copies.

> [!NOTE]
> **Status: alpha, pre-production.** Published on crates.io and tested in CI, but not
> yet used in production. Before 1.0, a minor version may change public APIs; every
> change is listed in [CHANGELOG.md](CHANGELOG.md).

## Quick start

Validate product data against its regulatory schema, sign it, and verify the
signature. This uses only the published crates.

```bash
rustup update stable
cargo new hello-dpp && cd hello-dpp
cargo add dpp-domain dpp-crypto serde_json anyhow tempfile
```

The first line matters. Each release needs a recent Rust, and with an older one `cargo add` takes an
earlier release without saying so, which this example does not compile with.

Replace `src/main.rs` with:

```rust
use dpp_crypto::{jws::signer, keystore::KeyStore};
use dpp_domain::schemas::VersionedSchemaRegistry;
use serde_json::json;

fn main() -> anyhow::Result<()> {
    // 1. Validate product data against the embedded, versioned JSON Schema.
    let schemas = VersionedSchemaRegistry::new();
    let (version, _) = schemas.latest("battery").expect("battery schema is embedded");

    // An industrial LFP battery of 4.8 kWh: over the 2 kWh line above which the
    // Battery Regulation requires a passport for an industrial battery placed on the
    // market or put into service.
    let data = json!({
        "productIdentifier": { "scheme": "gs1", "gtin": "09506000134352" },
        "batteryType": "industrial",
        "batteryChemistry": ["lithiumIonLFP"],
        "nominalVoltageV": 48.0,
        "nominalCapacityAh": 100.0,
        "ratedCapacityKwh": 4.8,
        "expectedLifetimeCycles": 3000
    });

    if let Err(e) = schemas.validate("battery", version, &data) {
        for err in &e.errors {
            println!("invalid at '{}': {}", err.field, err.message);
        }
        anyhow::bail!("validation failed");
    }
    println!("valid against battery schema v{version}");

    // 2. Sign it as a compact JWS with an Ed25519 key from an encrypted keystore: a new
    //    store each run, under the passphrase you typed, in a temporary directory that is
    //    removed when the program ends.
    let passphrase = std::env::var("KEYSTORE_PASSPHRASE")?;
    let dir = tempfile::tempdir()?;
    let store = KeyStore::create(dir.path().join("keys.json"), &passphrase)?;
    store.generate_key("issuer")?;
    let kid = store.public_key("issuer").expect("generated above").thumbprint_uri()?;
    let jws = signer::sign(&store, "issuer", &data, &kid)?;

    // 3. Verify the signature.
    println!("signature verifies: {}", signer::verify(&store, "issuer", &jws)?);
    Ok(())
}
```

```bash
read -rsp 'Keystore passphrase: ' KEYSTORE_PASSPHRASE && echo && export KEYSTORE_PASSPHRASE
cargo run
```

```text
valid against battery schema v3.0.0
signature verifies: true
```

The schema version is the newest one the installed `dpp-domain` embeds. The first build
compiles the dependency tree, which takes about a minute. Remove `"batteryType"` from
the data and the run stops with
`invalid at '': "batteryType" is a required property`.

More runnable examples, one per crate:

```bash
git clone https://github.com/odal-node/dpp-core && cd dpp-core
cargo run -p dpp-domain --example create_passport          # build, validate and publish a battery passport
cargo run -p dpp-crypto --example sign_and_verify          # keystore, Ed25519 key, JWS
cargo run -p dpp-vc --example credential_and_transfer      # issue a credential, transfer responsibility
cargo run -p dpp-digital-link --example parse_and_negotiate # parse a GS1 Digital Link, pick a link type
cargo run -p dpp-aas --example passport_to_aas             # map a passport to an AAS shell
cargo run -p dpp-rules --example regulatory_rules          # cross-field regulatory rules
cargo run -p dpp-calc --example calculate_metrics          # CO2e and repairability calculators
cargo run -p dpp-registry --example registry_identifiers   # EU registry identifiers
```

## Crates

| Crate | What it does |
|---|---|
| [`dpp-domain`](crates/dpp-domain) | Passport data model, port traits, the instrument catalog (which act applies to which product group, from when), per-field disclosure policy, and the versioned JSON Schemas |
| [`dpp-crypto`](crates/dpp-crypto) | Ed25519 and P-256/P-384/P-521 key management, JWS, COSE_Sign1, JCS, JAdES B-B/B-T/B-LT/B-LTA construction, SD-JWT selective disclosure, and an AES-256-GCM keystore with Argon2id key derivation |
| [`dpp-vc`](crates/dpp-vc) | W3C Verifiable Credentials and presentations secured as VC-JOSE-COSE (JWT, SD-JWT or COSE), SD-JWT VC, `did:web`, `did:key` and `did:webvh` DIDs, Bitstring Status List and Token Status List revocation, and the JSON-LD context |
| [`dpp-digital-link`](crates/dpp-digital-link) | GS1 Digital Link parsing and building, and link-type negotiation |
| [`dpp-aas`](crates/dpp-aas) | Asset Administration Shell projection of a passport: shells and per-product-group submodels |
| [`dpp-rules`](crates/dpp-rules) | Cross-field regulatory rules, `no_std` with no dependencies, shared by `dpp-domain` and the Wasm plugins |
| [`dpp-calc`](crates/dpp-calc) | CO2e and repairability calculators following EU methodologies, as pure functions; licensed factor data is injected, never bundled |
| [`dpp-registry`](crates/dpp-registry) | EU DPP registry request and response types, and the identifier mapping |
| [`dpp-plugin-traits`](crates/dpp-plugin-traits) | Contract between a product group plugin and its host: the interface file and the types |
| [`dpp-plugin-sdk`](crates/dpp-plugin-sdk) | SDK for plugin authors: the `export_plugin!` macro and a field `Validator` |
| [`dpp-vocab`](crates/dpp-vocab) | Register of external vocabularies: who publishes a term, under which licence, and what was verified |
| `dpp-tests` | Cross-crate integration tests and structural checks (not published) |

[`plugins/`](plugins) holds eleven product group plugins, built separately as
WebAssembly components, and an [example](plugins/examples/example-furniture) to copy.
`dpp-domain`, `dpp-registry`, `dpp-digital-link` and `dpp-aas` also build for
`wasm32-unknown-unknown`.

## How it fits together

The library does no network or database I/O; the one file it touches is the key file
`dpp_crypto::keystore::KeyStore` reads and writes. Anything that stores a passport, signs with a remote key,
seals, or talks to the EU registry is a **port trait** that your application
implements.

```mermaid
flowchart TB
    app["Your application<br/>(HTTP service, CLI, batch job)"]
    subgraph core["dpp-core"]
        domain["dpp-domain<br/>model, schemas, catalog, ports"]
        rules["dpp-rules"]
        crypto["dpp-crypto"]
        vc["dpp-vc"]
        dl["dpp-digital-link"]
        aas["dpp-aas"]
        reg["dpp-registry"]
    end
    plugins["product group plugins<br/>(Wasm components)"]
    app --> domain & vc & dl & aas & reg
    app -. "implements ports" .-> domain
    domain --> rules
    plugins --> rules
    vc --> crypto & domain
    dl & aas & reg --> domain
```

| Port trait | Kind | Implement it to |
|---|---|---|
| `PassportRepository` | async | Store and load passports |
| `ComplianceRegistry` + `ComplianceStrategy` | sync | Dispatch product-group-specific compliance checks |
| `IdentityPort` | async | Sign and verify passport JWS |
| `PluginHost` | sync | Run Wasm product group plugins |
| `BackupCopyPort` | async | Hold the independent back-up copy required by ESPR Art. 10(4) |
| `ArchivedVersionPort` | async | Keep a passport's historical versions (EN 18221 clause 4.2) |
| `PersonalDataPort` | async | Keep erasable personal data outside the signed passport |
| `RegistrySyncPort` | async | Register passports with the EU registry and track their status |
| `SealPort` | async | Apply an eIDAS qualified electronic seal |

The crate ships defaults and test doubles: `PassthroughRegistry`,
`LocalIdentityService` in `dpp-vc`, the in-memory implementations behind the
`test-utils` feature, and stub implementations of the back-up, registry and seal
ports (`GhostBackup`, `GhostRegistrySync`, `GhostSeal`). A stub reports itself as
one, so an application can refuse to run on it in production.

## What the library models

**Product groups as data.** Each product group (battery, textile, electronics, steel,
aluminium, construction, detergent, furniture, mattress, toy, tyre) is an embedded
manifest in
[`crates/dpp-domain/product-groups/`](crates/dpp-domain/product-groups) with
versioned schemas under [`crates/dpp-domain/schemas/`](crates/dpp-domain/schemas).
The manifest's `currentSchemaVersion` is the source of truth for the current
version. Old passports stay readable: read-time lenses upcast older product data to
newer schema versions without touching the signed bytes.

**The unsold-goods disclosure is not a product group.** ESPR Art. 24 reaches
discarded unsold consumer products generally, so the duty is an operator's over every
product group, and the disclosure is not the data of a passport. It has its own
module, `dpp_domain::unsold_goods`, and its own versioned schemas under
[`crates/dpp-domain/document-schemas/`](crates/dpp-domain/document-schemas).

**Applicable law as a set.** `InstrumentCatalog` records, per act and product group,
whether a passport is required and from when. Several acts can apply to one product
group at once (ESPR Art. 5(7) sets no precedence), so a determination is always made
under a named act.

**Per-field disclosure.** Every field has a class, and `ProductGroup::classes_for` says which
classes a reader's role sees. For a battery passport that is Art. 77(2) of the Battery
Regulation, and it is not a ranking:

| Reader | Battery Annex XIII | Sees |
|---|---|---|
| Public | point 1 | Battery-model information. No credential. |
| Repairer, remanufacturer, second-life operator, recycler | points 1 and 2 | Also composition, dismantling and safety of the model. |
| Purchaser, or whoever acts for them | points 1 and 4 | Also data on the individual battery: state of health, use history. |
| Notified body, market surveillance authority | points 1, 2 and 3 | Also the model data and conformity test reports. |

Every reader but the public proves their role with a Verifiable Credential. Other product
groups use the same classes through their manifest's `disclosure` map.

**Product identifiers under EN 18219 clause 5.** `ProductIdentifier` covers the
three schemes the standard offers as alternatives: a GS1 GTIN, an Identification
Link (EN IEC 61406 URL), and a DID. Schemes 2 and 3 need no GS1 membership.
Deserialisation goes through the constructors, so an invalid identifier cannot be
read back. A data carrier is not an identifier: `dpp-registry` maps a
`ProductIdentifier` to the registry's form and refuses an unmapped scheme instead
of deriving one from a carrier URL.

**Transfer of responsibility.** `TransferChain` is an append-only state machine of
handovers between economic operators. The outgoing operator signs the handover; the
hosting node records an attestation that the incoming operator accepted it. That
attestation is not the incoming operator's signature. The authoritative record of
who holds the obligations is the EU registry (Implementing Regulation (EU)
2026/1778, Art. 6a).

**Wasm plugins.** Product-group compliance checks can ship as WebAssembly components.
A plugin exports a versioned, typed interface and imports nothing, so it can only compute;
`product-group-battery` is the reference implementation. See
[`plugins/README.md`](plugins/README.md) and
[`crates/dpp-plugin-sdk`](crates/dpp-plugin-sdk).

## Develop

```bash
cargo build --workspace          # needs no database, no services, no environment variables
cargo nextest run --workspace    # unit and integration tests
just check                       # the CI gate: fmt, clippy, tests, doctests, plugins, docs, lockfiles, audit
```

`just demo` takes one passport of every product group from its data to a signed public view, through
the compiled plugins, and shows each step. `just demo battery` does it for one group.

`just check` compiles in parallel and can exhaust memory on a 16 GB machine; set
`CARGO_BUILD_JOBS=3` if it does. [CONTRIBUTING.md](CONTRIBUTING.md) covers setup,
conventions and the pull request flow.

## Documentation

- **API reference:** [docs.rs](https://docs.rs/dpp-domain), one page per crate.
- **Guided index:** [docs/README.md](docs/README.md), grouped by question.
- **Architecture:** [OVERVIEW.md](docs/architecture/OVERVIEW.md),
  [DATA-MODEL.md](docs/architecture/DATA-MODEL.md),
  [IDENTITY.md](docs/architecture/IDENTITY.md),
  [PLUGIN-HOST.md](docs/architecture/PLUGIN-HOST.md).
- **In practice:** [PUBLISHING.md](docs/architecture/PUBLISHING.md) takes product data to
  a signed passport, step by step; [KEY-STORE.md](docs/architecture/KEY-STORE.md) covers
  the file with your signing keys, its back-up and its loss.
- **Regulation:** [COMPLIANCE.md](docs/regulatory/COMPLIANCE.md) maps code to law,
  article by article; [CONFORMITY.md](docs/regulatory/CONFORMITY.md) is the
  alignment statement for assessment bodies.
- **Standards:** [STANDARDS.md](docs/architecture/STANDARDS.md) records each IETF,
  W3C, GS1, IDTA and ETSI specification the code uses, at which revision. A test
  fails when code cites an IETF document the register does not list.

## Regulatory scope

| Act | What the library implements |
|---|---|
| ESPR, Regulation (EU) 2024/1781 | Passport data model (Arts. 9 to 13, Annex III), per-actor access rights, the unsold-goods disclosure (Arts. 24 and 25) |
| Battery Regulation, Regulation (EU) 2023/1542 | Battery passport content (Annex XIII), per-category mandatory fields, the Art. 77(2) access assignment |
| Detergents, toys, construction products, phones and tablets | Product group manifests and schemas, each bound to its act in the instrument catalog |
| Delegated acts not yet adopted (textiles, steel and others) | Provisional schemas, marked as such, that follow the act as it is adopted |
| Other acts (end-of-life vehicles, packaging, critical raw materials) | Recorded in the instrument catalog; no product group is bound to them yet |

Passport start dates are in the instrument catalog, not in this README, so they are
never copied out of date.

**Harmonised standards.** Commission Implementing Decision (EU) 2026/1736 cites six
DPP system standards (EN 18216, 18219, 18220, 18221, 18222 and 18223). The code
follows parts of them, but **no conformance is claimed**: the ESPR Art. 41(2)
presumption requires a clause-by-clause assessment, and none has been published.

## Licence

[Apache License 2.0](LICENSE).

## Security

Report vulnerabilities privately to **security@odal-node.io**, never in a public
issue. See [SECURITY.md](SECURITY.md).
