# Contributing

How to build, test and change `dpp-core`.

**Open an issue first for anything larger than a typo.** This code encodes EU
regulation, and a change that looks like a refactor can move a rule to a place where no
test checks it. If the change touches a regulatory constant, threshold, date, product
scope or disclosure class, name the **primary source** you read in the issue: the
Official Journal text, the standard, or the regulator's own published guidance. A blog
post, summary or secondary tracker is not a source, and a change without a primary
source is not merged.

Documentation follows §10. The code of conduct is in
[GOVERNANCE.md](GOVERNANCE.md#code-of-conduct).

## 1. Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust | pinned in `rust-toolchain.toml` | [rustup.rs](https://rustup.rs) |
| just | latest | `cargo install just` |
| cargo-nextest | latest | `cargo install cargo-nextest` |
| cargo-audit | latest | `cargo install cargo-audit` |
| cargo-deny | latest | `cargo install cargo-deny` |

The `wasm32-unknown-unknown` target is only needed to build plugins or run
`just wasm-build`.

No Docker, database or external service is needed.

## 2. Build and test

```bash
git clone https://github.com/odal-node/dpp-core.git
cd dpp-core
just install-hooks      # pre-commit hook enforces Rule 5: green `just check` before commit
cargo build --workspace
cargo nextest run --workspace
just check
```

| Command | What it runs |
|---|---|
| `just install-hooks` | Install the pre-commit hook that enforces Rule 5: no commit without a green `just check` |
| `just check` | The local gate: format, clippy, plugin format and clippy, tests, doctests (each crate's README is compiled), plugin tests, plugin gate self-test, docs, lockfile check, `cargo audit` and `cargo deny`, the advisory register, and the repository guards in `scripts/` with their self-tests. It records the tree id so the pre-commit hook can verify it |
| `just ci` | `just check` plus the Wasm cross-compiles (`wasm-build`), the plugin builds and runs (`run-plugins`) and the test-count check (`test-count`). Run it before pushing. Hosted CI also runs jobs no recipe runs, such as the oracle suites |
| `just test` | `cargo nextest run --workspace --all-features` (no doctests) |
| `just test-doc` | Doctests, including the crate READMEs |
| `just lint` | `cargo clippy --workspace --all-targets --all-features -- -D warnings`, then the published crates alone against `SHIPPED_LINTS` (in the `justfile`) |
| `just fmt` | `cargo fmt --all` |
| `just build-plugins` | Build every product group plugin as a WebAssembly component |
| `just run-plugins` | Build every plugin, then run each compiled component as a host does, with nothing granted |
| `just try-plugin <plugin> <data>` | Run one compiled plugin on the data of one product and show what it answers |
| `just demo [group]` | Take one passport of every product group, or of the one named, from its data to a signed public view, and show each step |
| `just wasm-build` | Cross-compile the crates that must stay wasm-safe |
| `just schema-changes` | Regenerate `docs/architecture/SCHEMA-CHANGES.md` from the schemas |

`just --list` shows every recipe. `just check` does not cross-compile, so the Wasm
jobs can still fail in CI after it passes locally.

On a 16 GB machine, `just check` can run out of memory at full parallelism. Set
`CARGO_BUILD_JOBS=3` if it does.

## 3. Workspace layout

```text
dpp-core/
  Cargo.toml            workspace root: 12 member crates and benches
  crates/
    dpp-domain/         domain types, port traits, catalogs, VersionedSchemaRegistry
      product-groups/   one manifest per product group
      instruments/      one manifest per EU act
      schemas/          versioned JSON Schemas, embedded with include_str!
    dpp-rules/          no_std, zero-dependency cross-field regulatory rules
    dpp-crypto/         Ed25519/ECDSA, AES-GCM, JWS, COSE, JAdES, SD-JWT, encrypted keystore
    dpp-vc/             W3C VCs, did:web, did:key, did:webvh, status lists, LocalIdentityService, JSON-LD
    dpp-digital-link/   GS1 Digital Link parser, link-type negotiation
    dpp-aas/            Asset Administration Shell shells and submodels
    dpp-calc/           EU-methodology calculators (CO2e, repairability)
    dpp-plugin-traits/  contract between a plugin and its host
    dpp-plugin-sdk/     SDK for plugin authors: export_plugin! macro and Validator
    dpp-registry/       EU registry types (wasm32-safe)
    dpp-vocab/          external vocabulary register, one file per authority
    dpp-tests/          cross-crate integration tests and structural checks (not published)
  benches/              Criterion benchmarks
  plugins/              Wasm plugins, outside the workspace
    product-groups/     11 product group plugins (Wasm components)
    conformance/        runs the compiled plugins as a host does (a workspace of its own)
    examples/           example plugins to copy
  docs/                 architecture, regulatory and governance documents
```

### Dependency Rules

The dependency graph is acyclic:

```
dpp-rules         -> (standalone, no internal deps; no_std, zero-dep)
dpp-plugin-traits -> (standalone, no internal deps)
dpp-vocab         -> (standalone, no internal deps)
dpp-crypto        -> (none)
dpp-domain        -> dpp-rules
dpp-vc            -> dpp-domain, dpp-crypto, dpp-vocab
dpp-digital-link  -> dpp-domain, dpp-rules
dpp-aas           -> dpp-domain, dpp-vocab
dpp-registry      -> dpp-domain, dpp-rules
dpp-calc          -> dpp-rules
dpp-plugin-sdk    -> dpp-plugin-traits, dpp-rules
dpp-tests         -> dpp-domain, dpp-crypto, dpp-vc
                     + dev: dpp-digital-link, dpp-aas, dpp-registry, dpp-vocab, dpp-rules
dpp-benches       -> dev only: dpp-domain, dpp-crypto, dpp-vc, dpp-digital-link, dpp-aas, dpp-calc, dpp-tests, dpp-rules
```

`crates/dpp-tests/tests/crate_graph.rs` parses the block above and compares it with
the manifests, so update both together.

`dpp-rules` is the single home for identifier syntax (GTIN check digits, GS1 CSET 82).
Anything that must agree with the domain about whether an identifier is well formed
depends on it directly instead of restating the table. Because `dpp-rules` is `no_std`
with no dependencies, that edge costs nothing.

`dpp-tests` keeps three edges as normal dependencies because `src/fixtures/` is a
library used by the integration tests. The crate is `publish = false`, so none of these
edges reach a published graph.

**No crate's `[dependencies]` may name** axum, tokio, tower, sqlx, redis, reqwest, or
any other HTTP, database or infrastructure crate. A dependency that brings in an async
runtime or network I/O does not belong in this workspace.

The one exception is a test runtime in `[dev-dependencies]`: `tokio` with `rt` and
`macros` in `dpp-crypto`, `dpp-domain`, `dpp-vc` and `dpp-tests`, so `#[tokio::test]`
can drive the async port traits. It is never compiled into a published crate.

Plugins are held to a stricter rule. A plugin is deterministic and does no I/O, and it
runs inside a host as Wasm, so none of those crates may appear anywhere in
`plugins/Cargo.lock`, directly or transitively, not even `tokio` for tests.

## 4. Code conventions

### Where a file goes

[`docs/architecture/CODE-LAYOUT.md`](docs/architecture/CODE-LAYOUT.md) is the standard:
one public type per file, `mod.rs` is a pure index, tests live in a `tests` directory rather
than beside or inside the source, every file opens with a `//!` doc comment, and only `lib.rs` sits at a
crate's `src/` root.

Tests in `crates/dpp-tests/tests/` enforce most of these rules, so `just check` reports
a violation before a reviewer does. Each test carries a baseline of files that already
violate it. **Do not add a file to a baseline to make the check pass.** Fix the file, or
mark it with a `// LAYOUT-DEVIATION(rule N): <reason>` comment that states which rule it breaks
and why.

### No I/O in library code

Every crate compiles without I/O crates. Code that imports `axum`, `sqlx` or
`async-nats` belongs in your application.

`KeyStore` in `dpp-crypto` reads and writes its key file with `std::fs`. That is
configuration I/O (a local file the operator chose), not a call to a database or a
network service, and it is the only exception.

### Errors

Library crates define typed error enums with `thiserror`, so callers can match on
variants. No `String` errors in domain code.

```rust
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("key not found: {key_id}")]
    KeyNotFound { key_id: String },

    #[error("decryption failed")]
    DecryptionFailed,
}
```

### Logging

All crates use `tracing`. API keys, private keys and passphrases never appear in log
output.

### Lints and formatting

Code passes `just lint` and `cargo fmt --all --check`. Library code prints nothing: the
workspace lints refuse `println!`, `eprintln!` and `dbg!` outside tests and examples.

Published crates and plugins are held to more, in `SHIPPED_LINTS` in the `justfile`: no
`unsafe`, no `todo!`, no error dropped with `let _ =`, no text cut at a byte position. An
exception is an `#[allow(..., reason = "...")]` at the place itself. Tests are not held to these.

## 5. Tests

| Kind | Where | Scope |
|---|---|---|
| Unit tests | the module's own `tests/` directory, `src/<module>/tests/`, declared once as `#[cfg(test)] mod tests;` | Pure logic, and anything that needs a private item |
| Crate integration tests | `crates/<crate>/tests/` | One crate's public API |
| Cross-crate and structural tests | `crates/dpp-tests/tests/` | Behaviour across crates, layout rules, documentation drift |
| Doctests | each crate's README and doc comments | The examples readers copy |

No test needs Docker, a database or network access.

## 6. Changing a schema

A published schema version is never edited, except in its prose (`title`, `description`,
`$comment`, `examples`): a passport validated against it must stay valid against it, and
receive the same disclosure. Every other change is a new version, and
`scripts/schema-freeze-check.sh` refuses it in a file a release tag already holds. A `$id`
moves only with a line in `scripts/schema-id-moves.txt`, as all of them did once.

To add a version to an existing product group:

1. Add `crates/dpp-domain/schemas/<product-group>/v<version>.json`, with the `$id`
   `https://w3id.org/odal-node/schema/<product-group>/<version>`.
2. Add an `EmbeddedSchema` entry for it in `crates/dpp-domain/src/schemas/embedded.rs`.
3. If it becomes the current version, update `currentSchemaVersion` in
   `crates/dpp-domain/product-groups/<product-group>.json`.
4. Run `just schema-changes` to regenerate
   [`docs/architecture/SCHEMA-CHANGES.md`](docs/architecture/SCHEMA-CHANGES.md).
5. If the change is not purely additive, read
   [`docs/architecture/PERSISTED-SHAPES.md`](docs/architecture/PERSISTED-SHAPES.md)
   first. Every stored passport must still deserialise, or be refused on purpose by a
   version lens that has no safe bridge for it, with the reason documented there.

`just check` reports any document or table that has drifted from the schemas.

## 7. Commits

[Conventional Commits](https://www.conventionalcommits.org/) v1.0.0:

```text
<type>(<scope>): <subject>
```

- **Types:** `feat`, `fix`, `docs`, `refactor`, `test`, `perf`, `chore`, `ci`, `build`, `style`, `revert`. CI rejects any other type.
- **Scopes:** the crate or area touched, for example `domain`, `rules`, `crypto`, `vc`,
  `digital-link`, `aas`, `calc`, `registry`, `vocab`, `schemas`, `plugins`, `deps`,
  `ci`, `docs`. Never the repository's own name.
- **Subject:** imperative mood, under 50 characters.
- **Breaking change:** `!` after the scope, for example
  `feat(domain)!: remove deprecated field from Passport`.

```text
feat(crypto): verify JWS against an archived key
fix(domain): handle an empty product group in VersionedSchemaRegistry
docs(schemas): add battery v2.11.0
chore(deps): upgrade ed25519-dalek to 2.2.1
```

### Sign-off

Sign off every commit under the
[Developer Certificate of Origin v1.1](https://developercertificate.org/). The
`Signed-off-by:` line certifies that you wrote the contribution, or have the right to
submit it under Apache-2.0.

```bash
git commit -s -m "feat(domain): add a port trait"
```

## 8. Pull requests

- Every change goes through a pull request. Nobody pushes directly to `main`.
- CI passes: build, tests, clippy, audit, format, Wasm builds.
- A change to a port trait explains its effect on implementers.
- A new dependency is justified in the description.
- The pull request title is a Conventional Commit.
- The pull request records itself in `CHANGELOG.md` (see below).
- Branch names follow the type: `feat/schema-registry-versioning`,
  `fix/crypto-key-rotation-archive`, `docs/wasm-target-guide`.

### The changelog entry

Every pull request adds an entry under `## [Unreleased]` that cites it: its own
number, or the number of an issue its body closes (`Closes #123`), which is known
before the pull request exists. An entry it rewrites counts; a citation another change
already wrote does not. A change that needs no entry, such as a test-only
change or a CI pin, carries the `no-changelog` label and says why in its body, on a
line `No changelog: <reason>`. Dependabot's pull requests are exempt; a release
checks their bumps.

`.github/workflows/changelog.yml` enforces this (`scripts/changelog-check.sh`).
The citation is what lets a release be verified: every merged change maps to an
entry or to its stated reason for having none, Dependabot's aside, and every entry
to the change that made it true.

## 9. Security practices

- **No hard-coded secrets**, including in tests. Use temporary files with random names.
- **No `unsafe` code** without a recorded architecture decision. `just lint` refuses it.
- **No `unwrap()` or `expect()` on library code paths.** Tests and examples may use them.
- **`cargo audit` passes** in CI.

Report vulnerabilities privately to **security@odal-node.io**, never in a public issue.
See [SECURITY.md](SECURITY.md).

## 10. Documentation

- **Show, then explain.** Put the command or the code first and the reasoning after it.
- **Describe mechanisms, not virtues.** Say what the code does and when it refuses, not
  that it is safe or robust.
- **One fact, one home.** A version, date, count or list that already lives in code or
  in a generated file is linked, not copied into prose, where it would go stale without
  failing a test. Passport dates live in the instrument catalog in `dpp-domain`.
- **Say what is not done.** Planned behaviour is never written in the present tense.
  Describe it in the future tense and say what would make it true.
- **Cite EU acts by number and article**, for example "Regulation (EU) 2023/1542,
  Art. 77(2)". Official Journal text may be quoted. Any other regulatory date is written
  beside the article that sets it.
- **Never quote a CEN, CENELEC or ISO standard.** They are sold per reader. Cite the
  clause and describe what it requires in your own words.
- **Name no product built on this workspace and no path into another repository.** A
  reader who vendored a crate from crates.io can follow neither. Write what an
  implementation must do instead.
- **No em dashes and no double hyphens in public-facing prose.** The rule covers what a
  reader of the repository or of a published crate reads as documentation: the README
  files, `GOVERNANCE.md`, `SECURITY.md`, this file, everything under `docs/`, and every
  new `CHANGELOG.md` entry. Use a colon, a comma or a full stop instead. Headings use
  sentence case, and code blocks carry a language tag.
- **Code keeps its own forms.** Comments and doc comments are not held to the rule: a
  module opens with the rustdoc index form ``//! [`Item`] — summary``, and a module list
  uses ``//! - [`module`] — summary``. The `title` of a published JSON Schema keeps its
  form, because a released schema version is frozen. A released `CHANGELOG.md` section
  is a record and is not rewritten. `CLAUDE.md` instructs a coding assistant and is not
  documentation. A double hyphen inside a command or a quoted identifier is not prose.
