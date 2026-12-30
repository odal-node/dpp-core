# =============================================================================
# justfile — Odal Node (dpp-core) task runner
# Install: cargo install just
# Usage:   just <recipe>
# =============================================================================

# The directory prefix the product-group plugin crates share.
#
# One home for it, and a parameter on every recipe that globs it, so
# `plugin-gates-self-test` can drive those recipes against a prefix that
# matches nothing. These directories were once `plugins/sector-*`, and the
# rename is what silently emptied a glob before.
PLUGIN_PREFIX := "product-group"

# ---------------------------------------------------------------------------
# Quality gates
# ---------------------------------------------------------------------------

# Run all tests with nextest.
# --all-features is required, not cosmetic: no crate in this workspace turns on
# dpp-rules' `bundle` feature, so without it the signed-ruleset format and its
# fail-closed verification are never compiled or tested here at all.
test:
    cargo nextest run --workspace --all-features

# Run doctests, including each crate's README.
#
# Separate from `test` because `cargo nextest` does not run doctests at all —
# which is how every README example in this workspace went years without being
# compiled, several of them advertising functions that do not exist. Each
# publishable crate pulls its README in via a `ReadmeDoctests` item.
test-doc:
    cargo test --doc --workspace --all-features

# Run every example of every crate. `lint` compiles them, and one that compiles can
# still end in an error a reader meets first.
examples:
    #!/usr/bin/env bash
    set -euo pipefail
    ran=0
    for example in crates/*/examples/*.rs; do
        [ -f "$example" ] || continue
        crate="$(basename "$(dirname "$(dirname "$example")")")"
        name="$(basename "$example" .rs)"
        echo "Running $crate/$name..."
        cargo run --quiet --all-features -p "$crate" --example "$name" > /dev/null
        ran=$((ran + 1))
    done
    if [ "$ran" -eq 0 ]; then
        echo "No example found." >&2
        exit 1
    fi
    echo "Ran $ran examples."

# What a published crate or a plugin may not hold, beyond what Clippy refuses by itself.
#
# - `unsafe`, unless the place allows it and a SAFETY comment says why it is sound;
# - `todo!` and `unimplemented!`, which panic, and `mem::forget`, which keeps a key in memory;
# - `let _ =` on a result: the error is handled, logged, or let go with a reason;
# - a text cut at a byte position, which panics inside a character of several bytes.
#
# An exception is an `#[allow(..., reason = "...")]` at the place itself, and one without a
# reason is refused. Tests are not held to these: they cut what they wrote.
SHIPPED_LINTS := "-D unsafe_code -D clippy::undocumented_unsafe_blocks -D clippy::todo -D clippy::unimplemented -D clippy::mem_forget -D clippy::let_underscore_must_use -D clippy::string_slice -D clippy::allow_attributes_without_reason"

# Run clippy (all warnings are errors). --all-features for the reason above.
#
# The second command holds the published crates, and no test, to SHIPPED_LINTS.
lint:
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    cargo clippy --workspace --exclude dpp-tests --exclude dpp-benches --lib --all-features -- -D warnings {{SHIPPED_LINTS}}

# Format all code
fmt:
    cargo fmt --all

# Check formatting without modifying files (CI-safe)
fmt-check:
    cargo fmt --all --check

# Run security audit against RustSec advisory database, then the dependency
# policy `cargo audit` cannot express.
#
# The split is deliberate: `cargo audit` owns advisories, `cargo deny` owns the
# three questions it cannot answer — licences, duplicate/banned crates, and
# where a dependency came from. `deny check advisories` is left out rather than
# run twice.
#
# 🚨 Licences were unchecked until this was added, and the very first run
# rejected one: `webpki-root-certs` (CDLA-Permissive-2.0), reaching a *published
# Apache-2.0 library* as a runtime dependency. It is permissive and now
# explicitly allowed — but nothing had ever looked, which for a crate other
# people vendor is the part that mattered.
#
# 🚨 All four workspaces, not the root alone. `plugins/`, `fuzz/` and
# `plugins/conformance/` have their own lockfiles and manifests, and a scan of the root
# reads none of them: the first two were unchecked for advisories, licences and
# bans until this looped over them. Every
# workspace is scanned before the recipe fails, so one run names every finding.
audit:
    #!/usr/bin/env bash
    set -uo pipefail
    rc=0
    for ws in . plugins fuzz plugins/conformance; do
        echo "== $ws"
        cargo audit -f "$ws/Cargo.lock" --deny yanked || rc=1
        cargo deny --manifest-path "$ws/Cargo.toml" check bans licenses sources || rc=1
    done
    # Every ignored advisory carries a header that is checked, and the check
    # still refuses (`scripts/check-audit-register.sh`).
    bash scripts/check-audit-register.sh || rc=1
    bash scripts/check-audit-register.test.sh || rc=1
    exit "$rc"

# The committed lockfiles must match the manifests.
#
# 🚨 Committing a lockfile that nothing checks buys less than it looks like.
# Bump a version in a `Cargo.toml` without regenerating, and `cargo audit` and
# the daily advisory run keep scanning the **old** graph — authoritative-looking
# and wrong, which is the failure this whole branch is about. `--locked` fails
# instead of silently re-resolving. Regenerate with `just lock-regen`, never by
# hand. One per workspace, matching the four tracked lockfiles.
lock-check:
    #!/usr/bin/env bash
    set -euo pipefail
    for ws in . plugins fuzz plugins/conformance; do
        (cd "$ws" && cargo metadata --locked --format-version 1 > /dev/null) || {
            echo "ERROR: $ws/Cargo.lock does not match $ws/Cargo.toml. Run 'just lock-regen' and commit the lockfile."
            exit 1
        }
    done
    echo "4 lockfiles match their manifests."

# Bring all four lockfiles back in line with their manifests, moving only what a
# changed requirement forces.
#
# The repair for `lock-check`. A manifest edit (a Dependabot bump of a version in
# a `Cargo.toml` is the usual one) leaves the lockfile naming a version the
# requirement no longer accepts, and `--locked` refuses it. `--workspace` locks
# the workspace's own entries and whatever the changed requirement drags in, and
# no other dependency moves: re-locking `fuzz/` after a `serde_json` bump moved
# `serde_json` and left the other 61 where they were. `cargo update` with no flag
# would instead move every dependency to its newest release, which is a different
# change from the one being made. A bump of the lockfile alone leaves the two in
# step; a bump of the manifest is what strands the lockfile, and has left
# `fuzz/Cargo.lock` unsatisfiable under `--locked`. Not the release hook: that is
# `relock`, which leaves the root alone because cargo-release has already moved it.
lock-regen:
    #!/usr/bin/env bash
    set -euo pipefail
    for ws in . plugins fuzz plugins/conformance; do
        (cd "$ws" && cargo update --workspace)
    done

# The `pre-release-hook` in `crates/dpp-tests/Cargo.toml`, run by cargo-release
# before it commits or publishes anything: refuse a checkout that is not
# origin's main, refuse a commit whose image build did not pass, relock the three
# workspaces beside this one, then package every publishable crate. Packaging is
# last, and it is the step that stops a crate that cannot be packaged before the
# first crate is published.
pre-release: release-head-check release-image-check relock package-check

# Refuse a release from anything but main as origin has it. Runs in a dry run
# too, so the dry run shows the refusal. The reasons are in the script.
release-head-check:
    bash scripts/release-head-check.sh

# Refuse a release unless `.github/workflows/image-build.yml` passed on HEAD, which
# `release-head-check` has just shown is origin's main. Asks GitHub, so it needs `gh`
# signed in and a network, and refuses when it cannot ask. Runs in a dry run too, so
# the dry run shows the refusal. The reasons are in the script.
release-image-check:
    bash scripts/release-image-check.sh

# Re-resolve the lockfiles of the two workspaces beside this one, after a version
# moved. `plugins/` and `fuzz/` record the version of the workspace crates they take by
# path, and cargo-release only sees this workspace, so it leaves both lockfiles stale
# and `lock-check` red. It is the second step of `pre-release`;
# it runs under `cargo release --dry-run` too, so it does nothing there. By
# hand: `just relock`.
relock:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ "${DRY_RUN:-false}" = "true" ]; then
        echo "dry run: leaving the lockfiles beside the root alone."
        exit 0
    fi
    for ws in plugins fuzz plugins/conformance; do
        (cd "$ws" && cargo update --workspace)
    done

# Package every publishable crate and verify each one builds from its packaged
# form, the way crates.io receives it.
#
# The script gives each run a build folder of its own. In one that was used before, cargo
# checks the crates of the run before.
#
# Nothing else runs `cargo package`. A crate that cannot be packaged, such as one
# whose `include_str!` reaches outside its directory, fails only inside
# cargo-release, which publishes crates one at a time: the crates before it would
# already be on crates.io, and that cannot be undone. `pre-release` runs this
# before the first publish. `dpp-tests` and `dpp-benches` are `publish = false`
# and are left out.
#
# `--allow-dirty` is load-bearing in the hook. cargo-release writes its version bump
# and replacements before `pre-release` runs and commits them afterwards, so without
# the flag cargo package refuses the very tree the release is about to publish. It
# is safe because cargo-release refuses to start on a dirty tree: the only changes
# present at that point are its own. CI checks out a clean tree, so the flag changes
# nothing there.
package-check:
    bash scripts/package-check.sh

# Check the public API against the last published release.
#
# All members share one lockstep version, so every crate is republished on every
# release whether its API moved or not — which is exactly the condition under
# which a removal goes out unnoticed. It already has: 0.13.0 withdrew public
# constants and nothing said so. The first run of this recipe found a second,
# still unreleased: `dpp-aas::OWN_NAMESPACE` is gone from the public API and the
# version has not moved.
#
# `--release-type patch` is load-bearing and must not be removed. Without it the
# tool asks "does the version number admit the break?", and under the pre-1.0
# conventions in docs/governance/VERSIONING.md the answer is always yes: every
# release here is a lockstep **minor** bump, which below 1.0 *is* the breaking
# position, so the tool waives every lint. Measured on this workspace at
# 0.16.0 -> 0.17.0: **0 checks run, 253 skipped, "no semver update required"** —
# green because it stopped looking. With `--release-type patch` the same tree
# runs 223 checks per crate and reports every real break — seven of them on the
# merged 0.17.0 tree, across five lints: a removed const, enum, enum variant,
# module and struct field, plus a newly `#[deprecated]` method and the fields
# `BatteryData` gained (breaking for exhaustive struct literals).
#
# So this answers "what broke since the last published release", and gives the
# same answer before and after a version bump. A failure is not a defect by
# itself — pre-1.0 minor releases are allowed to break. It is the list that has
# to match CHANGELOG's `### Breaking` section, which is step 3 of the
# pre-release checklist in docs/governance/RELEASE.md.
#
# Every publishable crate is checked. `dpp-vocab` was excluded until 0.17.0
# because it had no crates.io baseline to compare against; it shipped in that
# release, so the exclusion is gone. A crate left excluded is a crate whose API
# nobody is checking, which is the same silence this recipe exists to break.
#
# 🚨 **It does not see a changed function parameter type, so the list it prints
# is a floor and not the answer.** Measured on 0.20.0 -> unreleased:
# `dpp_aas::build_aas_from_passport` went from `(&Passport, &str, Audience)` to
# `(&Passport, AssetIdentity<'_>, Audience)` — a change that breaks every caller
# — and the crate reported **"no semver update required"**. cargo-semver-checks
# has lints for items appearing and disappearing, not for a signature rewritten
# in place.
#
# So a release's `### Breaking` section cannot be assembled from this output
# alone: read the diff for signature changes as well. Writing that down because
# the comment above promises the opposite, and a break this cannot see is
# indistinguishable here from no break at all — which is the exact failure this
# recipe was added to prevent, one level up.
semver:
    cargo semver-checks check-release --workspace --release-type patch

# Build documentation (warns on missing docs)
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features

# Run Criterion benchmarks
bench:
    cargo bench --package dpp-benches

# Run each product-group plugin's own test suite on the host target.
#
# The plugins are excluded from the workspace, so `just test` does not reach
# them: a plugin can be broken while the workspace gate is green. Runs on the
# host (not wasm32) because these are ordinary #[cfg(test)] unit tests; the
# wasm build is covered separately by `build-plugins`.
test-plugins prefix=PLUGIN_PREFIX:
    #!/usr/bin/env bash
    set -euo pipefail
    ran=0
    for plugin in plugins/*/{{prefix}}-*; do
        [ -f "$plugin/Cargo.toml" ] || continue
        echo "Testing $plugin..."
        (cd "$plugin" && cargo test --quiet)
        ran=$((ran + 1))
    done
    # 🚨 A loop over a glob that matches nothing succeeds. This recipe printed
    # "All plugin tests passed." and exited 0 having tested nothing — and that
    # is not hypothetical: these directories were once `plugins/sector-*`, and
    # the CI job that globbed them went silently green at the rename. That job
    # gained this guard; this recipe, which is what `just check` runs, did not.
    [ "$ran" -gt 0 ] || { echo "ERROR: no plugins matched plugins/*/{{prefix}}-*"; exit 1; }
    echo "All $ran plugin test suites passed."

# Formatting and lint for the product-group plugins.
#
# 🚨 The plugins are `exclude`d from the workspace, so `cargo fmt --all` and
# `cargo clippy --workspace` do not reach them **at all**. Plugin code shipped
# for months with no formatting check and no lint: seven of the ten crates were
# unformatted when this recipe was first run. `test-plugins` covered their
# behaviour and nothing covered their shape.
fmt-check-plugins prefix=PLUGIN_PREFIX:
    #!/usr/bin/env bash
    set -euo pipefail
    ran=0
    for plugin in plugins/*/{{prefix}}-*; do
        [ -f "$plugin/Cargo.toml" ] || continue
        (cd "$plugin" && cargo fmt --check)
        ran=$((ran + 1))
    done
    [ "$ran" -gt 0 ] || { echo "ERROR: no plugins matched plugins/*/{{prefix}}-*"; exit 1; }
    echo "$ran plugin crates formatted correctly."

lint-plugins prefix=PLUGIN_PREFIX:
    #!/usr/bin/env bash
    set -euo pipefail
    ran=0
    for plugin in plugins/*/{{prefix}}-*; do
        [ -f "$plugin/Cargo.toml" ] || continue
        echo "Linting $plugin..."
        (cd "$plugin" && cargo clippy --all-targets -- -D warnings)
        (cd "$plugin" && cargo clippy --lib -- -D warnings {{SHIPPED_LINTS}})
        ran=$((ran + 1))
    done
    [ "$ran" -gt 0 ] || { echo "ERROR: no plugins matched plugins/*/{{prefix}}-*"; exit 1; }
    echo "$ran plugin crates linted clean."

# Format the plugins in place — the counterpart to `just fmt` for the crates
# `cargo fmt --all` cannot see.
fmt-plugins prefix=PLUGIN_PREFIX:
    #!/usr/bin/env bash
    set -euo pipefail
    for plugin in plugins/*/{{prefix}}-*; do
        [ -f "$plugin/Cargo.toml" ] || continue
        (cd "$plugin" && cargo fmt)
    done

# The gate itself needs a pull request's number, labels and body, so only CI
# (`.github/workflows/changelog.yml`) runs it.
# Prove changelog-check still refuses a pull request with no entry of its own.
changelog-check-self-test:
    bash scripts/changelog-check.test.sh

# The release checks run only when a release is cut or a tag is pushed, the one
# moment one that accepts everything would be found out. So each is proved to
# refuse here, on every pull request, before a release depends on it.
release-checks-self-test:
    bash scripts/release-head-check.test.sh
    bash scripts/release-image-check.test.sh
    bash scripts/release-tag-check.test.sh
    bash scripts/release-crates-check.test.sh
    bash scripts/package-check.test.sh

# A released schema version changes only in its prose. The reasons are in the
# script; the self-test proves it refuses every other change.
schema-freeze-check:
    bash scripts/schema-freeze-check.sh

schema-freeze-check-self-test:
    bash scripts/schema-freeze-check.test.sh

# Every fuzz target is built by fuzz/Cargo.toml, run by the nightly job, and
# named in fuzz/README.md.
fuzz-targets-check:
    bash scripts/fuzz-targets-check.sh

fuzz-targets-check-self-test:
    bash scripts/fuzz-targets-check.test.sh

# The check itself runs in each `*-oracle.yml`, on what the judge there wrote.
# Prove oracle-verdicts still refuses a judge that skipped a document.
oracle-verdicts-self-test:
    bash scripts/oracle-verdicts.test.sh

# Every guard script runs in some workflow, or is listed as local-only with why.
ci-guard-check:
    bash scripts/ci-guard-check.sh

ci-guard-check-self-test:
    bash scripts/ci-guard-check.test.sh

# Every CI tool and compiler is named by version, and every job has a time limit.
ci-pins-check:
    bash scripts/ci-pins-check.sh

ci-pins-check-self-test:
    bash scripts/ci-pins-check.test.sh

# Record the tree id of the current working tree.
#
# Runs at the end of `just check` so the pre-commit hook can prove the committed
# tree is the one that passed the gate. Uses a temporary index, so the real
# index is left untouched.
check-tree:
    bash scripts/check-tree.sh

# Prove check-tree and the pre-commit hook work together.
check-tree-self-test:
    bash scripts/check-tree.test.sh

# Install the git hooks directory.
#
# Sets `core.hooksPath` to `.githooks/` so git picks up the pre-commit hook
# that enforces Rule 5 of CLAUDE.md: never commit before a green `just check`.
# `--no-verify` still bypasses the hook, and CI remains the gate of record.
install-hooks:
    git config core.hooksPath .githooks
    @echo "Hooks installed. Pre-commit will refuse a commit whose tree has not passed \`just check\`."

# "Archive" means EN 18221 clause 4.2 version archiving, and never a status.
vocabulary-check:
    bash scripts/vocabulary-check.sh

vocabulary-check-self-test:
    bash scripts/vocabulary-check.test.sh

# No private key, signed token or key-store passphrase is written into a file: a test
# makes its own when it runs.
no-written-secrets:
    bash scripts/no-written-secrets.sh

no-written-secrets-self-test:
    bash scripts/no-written-secrets.test.sh

# Prove the vacuous-pass guards actually bite.
#
# Every looping gate above asserts it did some work, because the failure that
# keeps recurring here is a gate that succeeds without running. A guard nobody
# has watched fail is itself unverified, so this runs each loop against a glob
# that matches nothing and requires a non-zero exit.
plugin-gates-self-test:
    #!/usr/bin/env bash
    set -euo pipefail
    # 🚨 This drives the REAL recipes against a prefix that matches nothing,
    # which is why they take one. An earlier version re-implemented the guard
    # inline and ran that copy three times — it proved a fact about bash, not a
    # fact about these recipes, and would have stayed green if the guard were
    # deleted from any of them. That is the same vacuous pass the guards exist
    # to prevent, one level up.
    #
    # Each guard fires before the loop body, so no cargo invocation happens.
    for gate in test-plugins fmt-check-plugins lint-plugins build-plugins; do
        if just "$gate" no-such-prefix > /dev/null 2>&1; then
            echo "SELF-TEST FAILED: $gate passed on an empty match"
            exit 1
        fi
    done
    echo "Plugin gate guards fail on an empty match, as they must."

# Name the vocabulary records whose source has moved since they were read.
#
# Not in `check` or `ci`, deliberately: it asks GitHub and the authorities'
# own sites, and a gate that fails because someone else's server is down is a
# gate people stop trusting. Run it before a release and whenever a record is
# about to be relied on. Needs Node and an authenticated `gh`. Pass
# `--pins-only` to skip the URL check.
vocab-drift *args:
    node .github/scripts/vocab_drift.mjs {{args}}

# Compare the IETF rows of the standards register with the RFC Editor's index.
#
# Not in `check` or `ci`, deliberately, for the reason `vocab-drift` is not: it
# asks someone else's server, and a gate that fails because that server is down is
# a gate people stop trusting. CI runs it weekly as `standards-status.yml`. It
# reports and never edits the register, because `Read` records a person reading a
# source. `--self-test` runs it on fixtures; `--index FILE` uses a saved copy of
# the index. Needs Node.
standards-status *args:
    node .github/scripts/standards_status.mjs {{args}}

# Ask the European Commission's AdES reference implementation (DSS) what our
# JAdES signature actually is.
#
# Not in `check` or `ci`, deliberately. It needs a JVM and Maven, and `cargo
# build --workspace` succeeding with zero infrastructure is a property this
# project states publicly — the same reasoning that keeps the AAS loader oracle
# in its own workflow. CI runs this as `jades-oracle.yml`.
#
# Every Rust test of the JAdES module checks our output against our own reading
# of ETSI TS 119 182-1. A test built from a transcription agrees with the
# transcription, including wherever the transcription is wrong. This is the one
# check that is not circular.
#
# It asserts form and level only. The artefact is signed under a self-signed
# certificate, so DSS reports it untrusted — correctly, and that is not a
# failure. Trust needs a chain to a supervised trust service; qualified status
# needs a certificate, a creation device and a QTSP together.
jades-oracle:
    #!/usr/bin/env bash
    set -euo pipefail
    # Well-formedness first, and without a JVM. The oracle's first CI run failed
    # on an unparseable POM — `--` is illegal inside an XML comment (XML 1.0
    # clause 2.5) and a doc comment mentioned a command-line flag. That is
    # catchable on any machine, and was not being caught on the machines most
    # likely to edit the file: the ones without Maven, which skipped straight
    # past it.
    python3 -c "import xml.dom.minidom,sys; xml.dom.minidom.parse('.github/oracle/jades/pom.xml'); print('pom.xml is well-formed XML')"
    command -v mvn >/dev/null || { echo "Maven is not installed, so the DSS run is skipped. The POM check above still ran. CI runs the full oracle in jades-oracle.yml."; exit 0; }
    EMIT_JADES_ARTIFACT=1 cargo test -p dpp-crypto --test jades_oracle_artifact -- --nocapture
    (cd .github/oracle/jades && mvn -q -B package)
    bash .github/oracle/jades/check-artefacts.sh

# Run all gate checks (fmt → lint → test → plugin tests → doc → audit)
#
# The private-material scan is deliberately absent: it was removed pending a
# redesign, so nothing here checks for a leak into this public repository.
# `check-tree` runs last so it only records the tree when every other gate passed.
check: fmt-check lint fmt-check-plugins (fmt-check-plugins "example") lint-plugins (lint-plugins "example") test test-doc examples test-plugins (test-plugins "example") plugin-gates-self-test changelog-check-self-test release-checks-self-test schema-freeze-check schema-freeze-check-self-test fuzz-targets-check fuzz-targets-check-self-test oracle-verdicts-self-test ci-guard-check ci-guard-check-self-test ci-pins-check ci-pins-check-self-test vocabulary-check vocabulary-check-self-test no-written-secrets no-written-secrets-self-test doc lock-check audit check-tree-self-test check-tree

# `check` is a subset of CI: it never cross-compiles, so the two WASM jobs and
# the orphaned-tests guard can fail in CI on a change that passed locally. That
# is not hypothetical — a crate published as wasm32-safe can acquire a host-only
# dependency through an ordinary-looking call, and nothing in `check` notices.
#
# `doc` and `test-doc` used to run only here, which made this command the sole
# gate on a broken intra-doc link reaching a published crate. Two of them proved
# the point, so CI now has a `doc` job as well and the two are a mirror in that
# direction. Keeping them here too is not redundant: catching a bad link before
# a push is cheaper than after one. Keep in step with `.github/workflows/` when
# jobs change.
#
# `semver` is in neither, deliberately. It is not a gate: pre-1.0 minor releases
# are *allowed* to break, so its output is red for most of any cycle and a check
# that is red by design is one people stop reading. It belongs to the release,
# not to the commit — see `docs/governance/RELEASE.md` step 3. The pull-request
# job (`.github/workflows/semver.yml`) prints the same tool's list against the
# branch being merged into, and never fails, for the same reason.

# Everything CI runs, plus docs. Run before pushing; `check` is the inner loop.
ci: check wasm-build run-plugins test-count package-check

# `dpp-registry`, `dpp-domain`, `dpp-digital-link` and `dpp-aas` are consumed from
# WebAssembly, so none of them may reach for a host-only facility (platform
# entropy, filesystem, threads). Built per-crate, not workspace-wide, because most
# of the workspace is *not* wasm32-safe by design and never needs to be.

# Cross-compile the crates that must stay wasm32-safe.
wasm-build:
    #!/usr/bin/env bash
    set -euo pipefail
    for crate in dpp-registry dpp-domain dpp-digital-link dpp-aas; do
        echo "Building $crate (wasm32-unknown-unknown)..."
        (cd "crates/$crate" && cargo build --target wasm32-unknown-unknown --release)
    done
    echo "wasm32 builds passed."

# `dpp-tests` exists for cross-crate integration coverage; if it stops being
# built, every one of those tests disappears and the suite still reports green.
# Counting them is the only signal that they are still there at all.

# Guard against `dpp-tests` silently detaching from the workspace.
test-count:
    #!/usr/bin/env bash
    set -euo pipefail
    COUNT=$(cargo test -p dpp-tests --all-features --tests -- --list 2>&1 | grep -c ': test' || echo 0)
    echo "dpp-tests integration tests found: $COUNT"
    if [ "$COUNT" -eq 0 ]; then
        echo "ERROR: zero integration tests — dpp-tests may be orphaned from the workspace"
        exit 1
    fi

# ---------------------------------------------------------------------------
# Build
# ---------------------------------------------------------------------------

# Release build for all workspace crates
build:
    cargo build --workspace --release

# Build all Wasm product-group plugins (components for wasm32-unknown-unknown)
build-plugins prefix=PLUGIN_PREFIX:
    #!/usr/bin/env bash
    set -euo pipefail
    # Globbed, not listed. This recipe named its ten plugins one per line while
    # `test-plugins` and the CI wasm job globbed the same directory — so an
    # eleventh plugin would have been tested and linted here and never built,
    # which is the drift a hand-maintained list always ends in.
    built=0
    for plugin in plugins/*/{{prefix}}-*; do
        [ -f "$plugin/Cargo.toml" ] || continue
        echo "Building $plugin..."
        bash scripts/build-plugin.sh "$plugin"
        built=$((built + 1))
    done
    [ "$built" -gt 0 ] || { echo "ERROR: no plugins matched plugins/*/{{prefix}}-*"; exit 1; }
    echo "All $built plugins built."

# Run every compiled plugin the way a host does: in a WebAssembly runtime, with nothing
# granted, on the frozen documents of every schema version and on one with every field.
#
# `test-plugins` calls the Rust code on this machine. Nothing else runs what is shipped,
# the component. Not part of `check`, because a cold build of the runtime takes minutes;
# `ci` and the plugin job in CI run it.
run-plugins: build-plugins (build-plugins "example")
    cd plugins/conformance && cargo fmt --check
    cd plugins/conformance && cargo clippy --locked --all-targets -- -D warnings
    cd plugins/conformance && cargo test --locked
    cd plugins/conformance && cargo run --locked --quiet --example every_product_group > /dev/null
    just try-plugin plugins/target/wasm32-unknown-unknown/release/example_furniture.wasm plugins/examples/example-furniture/chair.json > /dev/null

# Run one compiled plugin on the data of one product and show what it answers. The plugin can
# be yours, from any folder. The date is the day the product was placed on the market.
# Usage: just try-plugin <plugin.wasm> <data.json> [YYYY-MM-DD]
try-plugin FILE DATA PLACED="":
    @cargo run --locked --quiet --manifest-path plugins/conformance/Cargo.toml --example one_plugin -- {{quote(FILE)}} {{quote(DATA)}} {{quote(PLACED)}}

# Take one passport of every product group the whole way and show it: assessed by its
# compiled plugin, labelled, published, signed and exported. Ends in an error at the first
# step that does not hold.
# Usage: just demo   or just demo battery for that group alone, which builds one plugin
demo GROUP="":
    #!/usr/bin/env bash
    set -euo pipefail
    group={{quote(GROUP)}}
    group="${group#product-group-}"
    if [ -z "$group" ]; then
        just build-plugins
    elif [ -d "plugins/product-groups/product-group-$group" ]; then
        just build-plugin "$group"
    fi
    # A name there is no plugin for is refused here, with the names there are.
    cd plugins/conformance
    cargo run --locked --quiet --example every_product_group -- "$group"

# Build a single product-group plugin and print the artifact path.
# Usage: just build-plugin product-group-battery   or just build-plugin battery
#
# Builds only. Installing the artifact wherever a host loads plugins from is
# that host's business, not this repo's — a build recipe here that wrote into a
# directory outside this checkout made this repo depend on a layout it cannot
# see, and named it in the process.
build-plugin PLUGIN:
    #!/usr/bin/env bash
    set -euo pipefail
    ROOT_DIR="$(pwd)"
    PLUGIN_RAW="{{PLUGIN}}"
    if [ -z "$PLUGIN_RAW" ]; then
        echo "Usage: just build-plugin product-group-battery  (or just build-plugin battery)"
        exit 1
    fi
    # Normalize name: accept "product-group-battery" or "battery"
    PLUGIN_NAME="${PLUGIN_RAW#product-group-}"
    PLUGIN_DIR="${ROOT_DIR}/plugins/product-groups/product-group-${PLUGIN_NAME}"
    if [ ! -d "$PLUGIN_DIR" ]; then
        echo "Plugin directory not found: $PLUGIN_DIR"
        exit 2
    fi
    echo "Building $PLUGIN_DIR"
    bash "$ROOT_DIR/scripts/build-plugin.sh" "$PLUGIN_DIR"
    # The product-group plugins share one workspace (plugins/Cargo.toml), so cargo
    # writes here — not to a target directory of the plugin's own, which older layouts
    # left behind and which a consumer globbing for *.wasm will happily find.
    ART="${ROOT_DIR}/plugins/target/wasm32-unknown-unknown/release/product_group_${PLUGIN_NAME}.wasm"
    if [ ! -f "$ART" ]; then
        echo "ERROR: cargo reported success but $ART does not exist."
        exit 3
    fi
    echo "Built $ART"

# ---------------------------------------------------------------------------
# Cleanup
# ---------------------------------------------------------------------------

# Clean build artefacts
clean:
    cargo clean

# Judge the Digital Link URIs we build with GS1's own syntax tooling.
#
# Deliberately outside `check`: it needs Node, and `cargo build --workspace`
# succeeding with no native toolchain is a property this project states
# publicly. The engine is pinned in .github/scripts/package.json — it is a
# CI-only dependency and never enters any published crate's graph.
#
# Skips cleanly when npm is absent, so a machine without Node still runs the
# Rust half (which checks our builder against our own parser) rather than
# failing on a missing tool.
gs1-oracle:
    #!/usr/bin/env bash
    set -euo pipefail
    EMIT_GS1_CORPUS=1 cargo test -p dpp-digital-link --test gs1_oracle_corpus
    if ! command -v npm >/dev/null 2>&1; then
        echo "npm not found — corpus built and self-checked, GS1 engine skipped."
        exit 0
    fi
    npm install --no-audit --no-fund --prefix .github/scripts
    NODE_PATH=.github/scripts/node_modules \
        node .github/scripts/gs1_syntax_oracle.mjs target/gs1-oracle/corpus.jsonl

# Freeze a product-group-data fixture for any declared schema version that lacks one.
#
# `tests/schema_compat.rs` asserts that every version the catalog claims to
# support still reads through `Passport::from_stored`. That only works if each
# version has a frozen document to test with, so adding a schema version fails
# the suite until this has been run and the new fixture committed.
#
# It never overwrites: a fixture regenerated from the current schema would agree
# with the current schema by construction and could not catch anything. If it
# cannot build a valid document — a pattern it has no representative value for —
# it says so and writes nothing, and that fixture is authored by hand.
freeze-schema-fixtures:
    FREEZE_SCHEMA_FIXTURES=1 cargo test -p dpp-domain --test schema_compat freeze_missing_fixtures -- --nocapture

# Regenerate docs/architecture/SCHEMA-CHANGES.md from the schema files.
#
# The report is a committed build artifact, like the engine's bundled OpenAPI:
# an artifact reviewable in the diff that causes it gets read, one that lives
# only in a CI run does not. `just check` fails if the two have drifted, so the
# record cannot fall behind the schemas it describes.
schema-changes:
    WRITE_SCHEMA_CHANGES=1 cargo test -p dpp-tests --test schema_changes the_committed -- --nocapture
