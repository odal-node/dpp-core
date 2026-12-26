# Release process

How `dpp-core` releases are prepared, checked and published to crates.io.

## Tooling

- [`cargo-release`](https://crates.io/crates/cargo-release): version bumps, git tags and
  crates.io publishing.
- [`cargo-semver-checks`](https://crates.io/crates/cargo-semver-checks): detects
  unintended breaking changes before release.
- [`cargo-audit`](https://rustsec.org/): checks dependencies against the RustSec advisory
  database.
- [`cargo-deny`](https://crates.io/crates/cargo-deny): checks dependency licences, bans and
  sources. `just check` runs it with `cargo-audit`, for every lockfile.

Install all four with
`cargo install cargo-release cargo-semver-checks cargo-audit cargo-deny`.

## Cadence

There is no fixed schedule. A release is cut when a meaningful set of changes has
accumulated and every check passes. A security fix is released as soon as it is verified.

## Pre-release checklist

Before running `cargo release`:

1. **CI is green:** the hosted CI run on the release commit passed. `just check` is the
   local preflight and does not replace it: it skips the Wasm cross-compiles, the packaging
   check, the plugin builds and the oracle suites.
2. **CHANGELOG.md is updated:** move the items from `[Unreleased]` to a new version heading
   with today's date, following Keep a Changelog.

   **And verified,** in `docs/governance/releases/vX.Y.Z.md`, merged with any CHANGELOG
   corrections it makes before the release pull request. It traces every pull request
   merged since the last tag to the entry that describes it, or says why it needs none;
   checks each entry's claims against the code at the release commit, citing the source,
   the test that pins it, or a measurement; and checks every issue those pull requests
   closed against what it asked for. The pull request template asks for an entry; only
   this step proves the entry is still true at release, after the rest of the release
   has merged around it. [`v0.23.0.md`](releases/v0.23.0.md) is the shape to copy.
3. **Breaking changes are reconciled:** run `just semver`. It lists the public API breaks it
   detects since the last published release, and **every entry must already appear under
   `### Breaking` in the CHANGELOG**. It misses some, such as a changed parameter type, so
   also read the diff of public signatures and record any break it finds the same way. An entry that does not is the finding: a break nobody
   recorded, which is how 0.13.0 withdrew public constants without announcing it.

   Do **not** read a red result as "change the bump level". Under the pre-1.0 rules in
   [`VERSIONING.md`](VERSIONING.md) a minor bump already admits breaking changes, so the
   bump level is never the answer, which is also why the recipe passes
   `--release-type patch`. Without it, `cargo semver-checks` sees a minor bump, waives all
   253 lints and reports "no semver update required" having checked nothing. Measured at
   0.16.0 to 0.17.0 on this workspace: 0 checks run.
4. **No `TODO` or `FIXME` in public API docs:** `grep -rn 'TODO\|FIXME' crates/` returns
   nothing in public doc comments.
5. **Doctests pass:** `just test-doc` (`cargo test --doc --workspace --all-features`).
6. **The documents are accurate:** every README, `CONTRIBUTING.md`, `SECURITY.md`, `CLAUDE.md`
   and every page under `docs/` is read against what the release changes, and corrected before
   the release pull request. `document_references.rs` finds a name, a path or a link that no
   longer exists. It cannot see a sentence that has become wrong, or a new behaviour that no
   page mentions.
7. **Dependencies reviewed:** no new dependency brings a problematic licence. Every
   dependency must be compatible with Apache-2.0.
8. **Standards re-read.** Re-read every row of
   [`docs/architecture/STANDARDS.md`](../architecture/STANDARDS.md) at its source and update
   its date:
   - RFCs at `https://www.rfc-editor.org/info/rfcNNNN`;
   - Internet-Drafts on the datatracker;
   - W3C specifications at `https://www.w3.org/TR/…`;
   - ETSI specifications in the `etsi.org/deliver` version listing;
   - IDTA and GS1 on their specification pages.

   A changed status is the finding. `standard_citations.rs` holds the IETF rows to the code,
   but it reads the register, not the IETF, so it cannot see an RFC become obsoleted. Run
   `just standards-status` first: it compares every IETF row with the RFC Editor's index and
   names the ones that differ, and it runs weekly between releases (`standards-status.yml`).
   That narrows the re-read for those rows without replacing it, since a row can be right
   about a status and stale about how the code uses the text. For the W3C, GS1, IDTA and
   ETSI rows, this re-read is the only check.

   The upstream vocabularies are read the same way. Run `just vocab-drift`: it checks every
   pin in `crates/dpp-vocab/vocabularies/` again and names the records whose source has
   moved. Read each named record again before the release, or say in its `finding` why
   not. It sees only what is pinned, which is why a test requires every `verified` record
   to pin something.
9. **Plugin version.** `plugins/Cargo.toml`'s `[workspace.package] version` must equal the
   workspace's, and the lockfiles of `plugins/` and `fuzz/` must agree (`just lock-check`).
   `cargo release` does both, through a replacement and a hook in
   `crates/dpp-tests/Cargo.toml`, because those are separate workspaces it does not
   otherwise see. Check that the dry run shows `Replacing in ../../plugins/Cargo.toml` with
   the version you mean to ship, and the `relock` hook's dry-run line. The lockfiles move
   only on `--execute`, where the release commit names `plugins/Cargo.toml`,
   `plugins/Cargo.lock`, `fuzz/Cargo.lock` and `plugins/conformance/Cargo.lock`.
   When the version bump comes in on a feature pull request, that pull request does the
   same by hand: edit the line and run `just relock`.
10. **A consumer passes against this commit.** A published crate cannot be taken back: a
    yank only stops new lockfiles resolving to it. And this repository's suites cannot
    see how a consumer stores what it returns. A lens every suite here passes can still
    leave a consumer unable to change a passport it published before upgrading
    ([PERSISTED-SHAPES.md](../architecture/PERSISTED-SHAPES.md) §4). So before
    `--execute`, at least one consumer that stores passports builds against this exact
    commit, through a `[patch.crates-io]`, and runs its persisted-data and upgrade tests,
    including an upgrade from a database its own previous release wrote. A red run stops
    the release, and the fix lands here first.
11. **The image build passed on this commit.** `.github/workflows/image-build.yml` runs on
    every push to `main`. It builds the `vc-jose-cose-suite` harness into a container image
    from that commit, with an image recipe and run procedure kept outside this repository,
    and runs the W3C VC-JOSE-COSE suite against the image. A pass means every row of every
    enabled feature ran and got the verdict the suite expects, the same standard
    [`vc-jose-cose-suite.yml`](../../.github/workflows/vc-jose-cose-suite.yml) holds the
    binary to. The image can fail where the binary does not, so this is the one place that
    builds it, and a tag is pushed too late to be that place: crates are published before
    they are tagged. `just pre-release` enforces the step, below.

## Publishing order

Because of inter-crate dependencies, crates are published in topological order:

1. `dpp-rules` (no workspace dependencies)
2. `dpp-plugin-traits` (no workspace dependencies)
3. `dpp-crypto` (no workspace dependencies)
4. `dpp-calc` (depends on `dpp-rules`)
5. `dpp-vocab` (no workspace dependencies, by design)
6. `dpp-domain` (depends on `dpp-rules`)
7. `dpp-registry` (depends on `dpp-domain` and `dpp-rules`)
8. `dpp-digital-link` (depends on `dpp-domain` and `dpp-rules`)
9. `dpp-aas` (depends on `dpp-domain` and `dpp-vocab`)
10. `dpp-vc` (depends on `dpp-domain`, `dpp-crypto` and `dpp-vocab`)
11. `dpp-plugin-sdk` (depends on `dpp-plugin-traits` and `dpp-rules`)

`dpp-vocab` was first published in 0.17.0. Until then `just semver` excluded it, because a
crate with no crates.io baseline has nothing to compare against; that exclusion has been
removed. **A new crate needs the same treatment exactly once:** exclude it for its first
release, then put it back. Leaving it out means nobody checks its public API.

`dpp-tests` is `publish = false` and never published, but it shares the lockstep version.
`cargo-release` handles publishing order when run from the workspace root with
`--workspace`.

`dpp-benches` is pinned at `version = "0.0.0"`, outside lockstep (see
[`VERSIONING.md`](VERSIONING.md)), so it must always be excluded or `cargo-release` will try
to bump it.

`[workspace.metadata.release]` in the root `Cargo.toml` sets the tag scheme to one
annotated `vX.Y.Z` tag with the message `Release version X.Y.Z` for the whole release,
instead of cargo-release's default of one tag per publishable crate.

## Release command

**Check `Cargo.toml` first.** Here the version bump usually comes in on a feature pull
request rather than at release time, so by now `[workspace.package] version` is often
*already* the version you intend to ship. Passing a bump level in that state releases the
version **after** the one you meant:

```bash
# The version in Cargo.toml is already the one you are shipping (the usual case).
# No level argument: publish and tag what is there.
cargo release --workspace --exclude dpp-benches --dry-run
cargo release --workspace --exclude dpp-benches --execute
```

```bash
# The version in Cargo.toml is still the last released one, and cargo-release
# should bump it.
cargo release minor --workspace --exclude dpp-benches --dry-run
cargo release minor --workspace --exclude dpp-benches --execute
```

Replace `minor` with `patch` or `major` as the [versioning policy](VERSIONING.md) requires.
`--execute` also pushes the commit and tag to `origin` unless `--no-push` is given.

**Run it from `main`, exactly as `origin` has it.** A crates.io publish cannot be undone,
only yanked, so two checks stop a release from anything else before it publishes, in
the dry run too. `allow-branch = ["main"]` in the root `Cargo.toml` makes every
cargo-release step refuse another branch by name. The pre-release hook (`just
pre-release`) then fetches and refuses a `main` that is behind `origin/main` or has
commits it does not (`scripts/release-head-check.sh`). `allow-branch` binds every
step, but the hook runs only in a full release: `cargo release publish` run as a single
step skips it, so release with the full command above.

**And from a commit whose image build passed.** The next step of the hook refuses a
release unless the most recent run of `image-build.yml` on `HEAD`, which the step above
has just shown is `origin/main`, has finished and concluded `success`
(`scripts/release-image-check.sh`). It asks GitHub through `gh`, so it needs `gh` signed in
(`gh auth login`) and a network. It refuses whenever it cannot be sure: no run on the
commit yet, a run still queued or in progress, a failed, cancelled or timed-out run, no
`gh`, no network, or an answer it cannot read. Nothing passes by default, and there is no
override: a release waits for the run, or the run is fixed or dispatched again
(`gh workflow run image-build.yml`) and passes. The latest run decides, so a commit whose
run was dispatched again and failed is refused even if an earlier run passed. It runs in the
dry run too, and a dry run on a commit the build has not passed on fails there, by design.
A release that moves the version is checked at the commit before the bump, because the
hook runs before cargo-release commits it; the run speaks for that commit and not for the
version line, which is why the usual case, a bump that already arrived on a pull request,
needs no care.

Read the dry run's output rather than skimming it: it names the exact version each crate
will be published at, which tells you which of the two cases you are in.

## After the release

1. Check that the crates appear on [crates.io](https://crates.io/) and that the docs.rs
   builds succeed.
2. Check that the `v<version>` tag is on `origin`. If cargo-release did not push one,
   tag the commit the crates were published from **by its full hash**, since `git tag`
   without a commit tags whatever is checked out:

   ```bash
   git tag -a v<version> <release-commit-sha> -m "Release version <version>"
   git push origin v<version>
   ```

   Pushing the tag runs the **Release tag** workflow. It refuses a tag whose commit is
   not on `main`, whose name is not `v` followed by that commit's `Cargo.toml` version
   (`scripts/release-tag-check.sh`), or whose commit is not the one every published
   crate records in its `.cargo_vcs_info.json` (`scripts/release-crates-check.sh`). It
   cannot stop a publish, which has already happened. On a red run, read which check
   failed before touching the tag. A crate that could not be downloaded is crates.io
   or the network, not the tag: re-run the workflow. Only when the tag names the wrong
   commit, delete it with `git tag -d v<version>` and
   `git push origin :refs/tags/v<version>`, then tag the commit the crates record.
3. Create a GitHub Release from the tag, with a summary taken from CHANGELOG.md.
4. Announce the release in the project's channels.

## Yanking a release

If a published version has a critical defect:

1. `cargo yank --version <ver> <crate>` for each affected crate.
2. Publish a patch release with the fix.
3. Add a **Yanked** note to CHANGELOG.md explaining why.

Yanking is a last resort. Prefer a patch release where possible, because yanking breaks
downstream `Cargo.lock` files.

## Product group plugins

The Wasm product group plugins (`plugins/product-groups/product-group-*`) are outside the workspace and
are not published to crates.io, and no release ships their `.wasm` files. Their version and
lockfile are still part of every release:

**Their version is the workspace version, in lockstep.** `plugins/Cargo.toml` is a separate
workspace, so cargo does not move it. Whoever moves the workspace version moves
`[workspace.package] version` there to match, then runs `cargo update -w` in `plugins/`
(`just lock-check` fails until the lockfile agrees).
`crates/dpp-tests/tests/plugin_version_lockstep.rs` fails when the two differ.

This is not "bump the plugins when a plugin changes". A plugin changes whenever
`dpp-plugin-sdk`, `dpp-plugin-traits` or `dpp-rules` does, and none of those is under
`plugins/`: over the eleven releases from 0.11.0 to 0.21.0, `plugins/` itself changed in
four and that set of crates in seven. The version is an identity, not a compatibility
signal (a host decides on the contract version and `SchemaVersionRange`), so a plugin version
that moves when no plugin changed costs nothing, while one that stays put through a change
describes different artefacts with one string, as it did for nine releases.

## References

- [cargo-release](https://crates.io/crates/cargo-release)
- [Publishing on crates.io](https://doc.rust-lang.org/cargo/reference/publishing.html)
- [Versioning policy](VERSIONING.md)
