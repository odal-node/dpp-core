//! Drift tripwires for `docs/architecture/CODE-LAYOUT.md`.
//!
//! One test per enforced rule. Rule 2 lives in its own file
//! (`mod_rs_is_pure_index.rs`) because it predates this one and works; the rest
//! are here, sharing one directory walk.
//!
//! # How these fail
//!
//! Each test carries a `BASELINE`: the files that already violated the rule when
//! it landed. Those are allowed. **Anything not on the list fails.** So the rules
//! bind for all new and moved code from day one while the backlog is worked
//! through separately, and a shrinking baseline is the visible measure of that.
//!
//! **Never add to a baseline to go green.** That is what
//! `// LAYOUT-DEVIATION(rule N): <reason>` is for: it is greppable and it has to
//! state a reason, where a baseline entry states nothing. It excuses its file from the
//! rule it names and from no other, and one that excuses nothing fails.
//!
//! A stale baseline entry is also a failure: a file that has been fixed must be
//! removed from the list, or the list slowly stops describing anything.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

/// What a marker line starts with. `(rule N): <reason>` follows.
const DEVIATION_MARKER: &str = "// LAYOUT-DEVIATION";

/// The files that break a rule, each with a detail to print ("892 lines").
type Found = BTreeMap<String, String>;

/// Rule 4's target, in lines. The figure to write to.
const TESTS_FILE_TARGET_LINES: usize = 400;

/// Rule 4's tripwire, in lines — the target plus a ±100 tolerance.
///
/// 400 is a judgement about navigability, not a measurement, and enforcing a
/// judgement to the line produces churn rather than better files: a 407-line
/// file gets split at whatever seam is nearest the limit, which is rarely the
/// seam the reader wanted. The tolerance keeps the guidance at 400 while the
/// build only objects once a file is past any reasonable reading of it.
///
/// A file between the two is conforming, not deviating, and needs no marker.
const MAX_TESTS_FILE_LINES: usize = TESTS_FILE_TARGET_LINES + 100;

/// Rule 1's proxy: a file with this many public types has stopped being about
/// one thing. Three rather than two because a type and its own error enum are
/// one concept and should not need a marker.
const MAX_PUBLIC_TYPES: usize = 3;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

/// Every `src` directory this standard governs: all workspace crates and all
/// Wasm plugins.
///
/// Discovered rather than listed. A hardcoded roster is how a new crate ends up
/// silently unchecked, which is the same failure mode these tests exist to
/// prevent.
fn governed_src_dirs() -> Vec<PathBuf> {
    let root = workspace_root();
    let mut dirs = Vec::new();
    for group in [
        "crates",
        "plugins",
        "plugins/product-groups",
        "plugins/examples",
    ] {
        let Ok(entries) = fs::read_dir(root.join(group)) else {
            continue;
        };
        for entry in entries.flatten() {
            let src = entry.path().join("src");
            if src.is_dir() {
                dirs.push(src);
            }
        }
    }
    assert!(
        dirs.len() > 10,
        "expected to discover the crates and plugins, found {} — has the repo layout moved?",
        dirs.len()
    );
    dirs
}

fn find_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            find_rs_files(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

/// Repo-relative, forward-slashed, so a baseline entry reads the same on every
/// platform and in every diff.
fn rel(path: &Path) -> String {
    let root = workspace_root();
    let root = root.canonicalize().unwrap_or(root);
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    path.strip_prefix(&root)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// The rule a marker line names, or `None` for a marker that names none or gives no
/// reason.
fn rule_named(marker: &str) -> Option<u8> {
    let (rule, reason) = marker
        .strip_prefix(DEVIATION_MARKER)?
        .strip_prefix("(rule ")?
        .split_once("):")?;
    if reason.trim().is_empty() {
        return None;
    }
    rule.parse().ok()
}

/// Every marker line of a source file.
fn markers(src: &str) -> impl Iterator<Item = &str> {
    src.lines()
        .map(str::trim)
        .filter(|line| line.starts_with(DEVIATION_MARKER))
}

/// Whether the file at this repo-relative path says it breaks `rule`.
fn excused(path: &str, rule: u8) -> bool {
    read_source(&workspace_root().join(path))
        .is_some_and(|src| markers(&src).any(|marker| rule_named(marker) == Some(rule)))
}

/// Read a source file with any UTF-8 byte-order mark stripped.
///
/// U+FEFF is not whitespace, so `trim_start` leaves it in place and a file an
/// editor saved with a BOM reads as `\u{feff}//! …`. Rule 8 then reports it as
/// having no module doc when line 1 plainly is one. Two files in this workspace
/// were baselined on exactly that misreading, and on Windows a BOM is one
/// careless "save as" away — so it is stripped once, here, for every rule.
fn read_source(path: &Path) -> Option<String> {
    let src = fs::read_to_string(path).ok()?;
    Some(match src.strip_prefix('\u{feff}') {
        Some(stripped) => stripped.to_owned(),
        None => src,
    })
}

/// Whether `path` sits inside a directory named `tests` below its crate's `src`.
///
/// This is where `CODE-LAYOUT.md` rule 7 puts every unit test, so it is also what
/// every rule that treats test code differently asks.
fn in_tests_dir(path: &Path) -> bool {
    let relative = rel(path);
    let Some((_, after_src)) = relative.split_once("/src/") else {
        return false;
    };
    let mut parts: Vec<&str> = after_src.split('/').collect();
    parts.pop(); // the file name
    parts.contains(&"tests")
}

/// Compare found violations against the markers and the baseline, and report both
/// directions.
///
/// Fails on a new violation *and* on a stale baseline entry, because a list that
/// is never pruned stops being a record of anything.
///
/// `found` maps a repo-relative path to a human detail ("892 lines"). **Only the
/// path is matched against the baseline.** Putting the measurement in the key
/// would make every baselined file fail the moment anyone touched it for an
/// unrelated reason, and a tripwire that fires on innocent edits is one that
/// gets deleted.
fn hold(number: u8, rule: &str, found: &Found, baseline: &[&str]) {
    let rule = format!("CODE-LAYOUT.md rule {number} — {rule}");
    let baseline: BTreeSet<String> = baseline.iter().map(|s| (*s).to_owned()).collect();
    let found_paths: BTreeSet<String> = found
        .keys()
        .filter(|path| !excused(path, number))
        .cloned()
        .collect();

    let new: Vec<&String> = found_paths.difference(&baseline).collect();
    let fixed: Vec<&String> = baseline.difference(&found_paths).collect();

    let mut message = String::new();
    if !new.is_empty() {
        message.push_str(&format!(
            "\n{rule}\n\nThese files break the rule and are not in the baseline:\n"
        ));
        for v in &new {
            let detail = found.get(*v).map(String::as_str).unwrap_or("");
            if detail.is_empty() {
                message.push_str(&format!("  {v}\n"));
            } else {
                message.push_str(&format!("  {v}  ({detail})\n"));
            }
        }
        message.push_str(&format!(
            "\nFix the file, or mark it `{DEVIATION_MARKER}(rule {number}): <reason>`. \
             Do not add it to the baseline.\n"
        ));
    }
    if !fixed.is_empty() {
        message.push_str(&format!(
            "\n{rule}\n\nThese are in the baseline but no longer violate it — \
             remove them from the baseline:\n"
        ));
        for v in &fixed {
            message.push_str(&format!("  {v}\n"));
        }
    }
    assert!(message.is_empty(), "{message}");
}

/// Strip every comment line, so an illustrative `pub struct Foo` inside a doc
/// example is not counted as an item.
///
/// Shared by the rule 1 and rule 7 scanners. Mirrors the same handling in
/// `mod_rs_is_pure_index.rs`, which needs it for the same reason: this crate's
/// doc comments contain a lot of illustrative Rust.
///
/// No fence tracking, deliberately. Every line inside a ```` ``` ```` block in a
/// doc comment is itself a `///` or `//!` line, so dropping comment lines
/// already drops the examples. An earlier version carried an `in_doctest` flag
/// that could never be observed on a code line — but an odd number of fences
/// anywhere in a file latched it `true` and silently swallowed every remaining
/// line, which would have taken rules 1 and 7 off duty for that file with
/// nothing going red.
fn code_lines(src: &str) -> Vec<&str> {
    src.lines()
        .map(str::trim)
        .filter(|line| !line.starts_with("//"))
        .collect()
}

/// The name of every public type a source file declares.
fn public_types(src: &str) -> Vec<String> {
    code_lines(src)
        .iter()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("pub struct ")
                .or_else(|| line.strip_prefix("pub enum "))
                .or_else(|| line.strip_prefix("pub trait "))?;
            rest.split(|c: char| !c.is_alphanumeric() && c != '_')
                .next()
                .map(str::to_owned)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Rule 1 + 5 — one public type per file, when the type has gravity
// ---------------------------------------------------------------------------

/// Files that already declared three or more public types when this landed.
const ONE_TYPE_PER_FILE_BASELINE: &[&str] = &[
    "crates/dpp-aas/src/model/metamodel.rs",
    "crates/dpp-calc/src/co2e/calculator/calculation.rs",
    "crates/dpp-calc/src/co2e/cfb/calculation.rs",
    "crates/dpp-calc/src/kernel/ruleset.rs",
    "crates/dpp-calc/src/recycled_content/thresholds.rs",
    "crates/dpp-calc/src/repairability/calculator/calculation.rs",
    "crates/dpp-calc/src/repairability_index/thresholds.rs",
    "crates/dpp-crypto/src/jades/header.rs",
    "crates/dpp-crypto/src/keystore/store.rs",
    "crates/dpp-plugin-traits/src/result/plugin_result.rs",
    "crates/dpp-registry/src/error/registry_error.rs",
    "crates/dpp-registry/src/identifiers/registry_identifier.rs",
    "crates/dpp-rules/src/batteries/recycled_content/thresholds.rs",
    "crates/dpp-rules/src/bundle/types.rs",
    "crates/dpp-rules/src/chemicals/svhc/candidate_list.rs",
    "crates/dpp-vc/src/credential/trust.rs",
    "crates/dpp-vc/src/credential/types.rs",
];

fn crowded_files() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // `mod.rs` is rule 2's problem; `lib.rs` legitimately re-exports;
            // a tests file's fixtures are not the module's public surface.
            if matches!(name, "mod.rs" | "lib.rs") || in_tests_dir(&path) {
                continue;
            }
            let Some(src) = read_source(&path) else {
                continue;
            };
            let count = public_types(&src).len();
            if count >= MAX_PUBLIC_TYPES {
                found.insert(rel(&path), format!("{count} public types"));
            }
        }
    }
    found
}

#[test]
fn rule_1_one_public_type_per_file() {
    hold(
        1,
        "one public type per file, when the type has gravity",
        &crowded_files(),
        ONE_TYPE_PER_FILE_BASELINE,
    );
}

// ---------------------------------------------------------------------------
// Rule 4 — a file in a tests directory splits when it passes 400 lines (tripwire at 500)
// ---------------------------------------------------------------------------

// Empty. The five files that were on it were moved into a `tests` directory and
// split along their seams when rule 4 began to govern every file there.
const TESTS_FILE_SIZE_BASELINE: &[&str] = &[];

fn long_tests_files() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            // Every file in a `tests` directory under `src/`. Crate-level `tests/`
            // directories are not governed: `governed_src_dirs` does not reach them.
            if !in_tests_dir(&path) {
                continue;
            }
            let Some(src) = read_source(&path) else {
                continue;
            };
            let lines = src.lines().count();
            if lines > MAX_TESTS_FILE_LINES {
                found.insert(rel(&path), format!("{lines} lines"));
            }
        }
    }
    found
}

#[test]
fn rule_4_tests_files_are_navigable() {
    hold(
        4,
        &format!(
            "a file in a tests directory splits when it passes \
             {TESTS_FILE_TARGET_LINES} lines; the build objects past \
             {MAX_TESTS_FILE_LINES}"
        ),
        &long_tests_files(),
        TESTS_FILE_SIZE_BASELINE,
    );
}

// ---------------------------------------------------------------------------
// Rule 6 + 9 — only lib.rs at src root, plus test_support.rs
// ---------------------------------------------------------------------------

// Empty. Every module that sat loose in a crate's `src/` root became a directory.
const ROOT_FILES_BASELINE: &[&str] = &[];

fn loose_root_files() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() || path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // Rule 9 makes `test_support.rs` the one permitted exception.
            if matches!(name, "lib.rs" | "main.rs" | "test_support.rs") {
                continue;
            }
            found.insert(rel(&path), String::new());
        }
    }
    found
}

#[test]
fn rule_6_only_lib_rs_at_src_root() {
    hold(
        6,
        "only lib.rs at a crate's src root (rule 9 allows test_support.rs)",
        &loose_root_files(),
        ROOT_FILES_BASELINE,
    );
}

// ---------------------------------------------------------------------------
// Rule 7 — every test lives in a directory named `tests`
// ---------------------------------------------------------------------------

// Empty. Every inline test module and every sibling test file moved into the
// `tests` directory of its module.
const INLINE_TESTS_BASELINE: &[&str] = &[];

/// Whether a line of code starts a test the harness will run.
fn starts_a_test(line: &str) -> bool {
    line.starts_with("#[test]")
        || line.starts_with("#[tokio::test")
        || line.starts_with("proptest!")
}

/// The module name on a `mod <name> {` or `mod <name>;` line, with which of the
/// two it is. `None` for any other line.
fn module_declared(line: &str) -> Option<(&str, bool)> {
    let rest = line
        .strip_prefix("pub(crate) mod ")
        .or_else(|| line.strip_prefix("pub(super) mod "))
        .or_else(|| line.strip_prefix("pub mod "))
        .or_else(|| line.strip_prefix("mod "))?;
    if let Some(name) = rest.strip_suffix('{') {
        return Some((name.trim(), true));
    }
    rest.strip_suffix(';').map(|name| (name.trim(), false))
}

fn misplaced_tests() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            // A `tests` directory is where the tests are meant to be.
            if in_tests_dir(&path) {
                continue;
            }
            let Some(src) = read_source(&path) else {
                continue;
            };
            let mut reasons: BTreeSet<&str> = BTreeSet::new();
            for line in code_lines(&src) {
                if starts_a_test(line) {
                    reasons.insert("a test outside a tests directory");
                }
                // `#[cfg(test)] mod tests;` is the one allowed declaration. What
                // is refused is a test module of any other name, or one written
                // out inline, since an inline module has no file of its own.
                //
                // Any test-ish name counts, not just `tests`. An earlier version
                // matched `mod tests {` alone and so missed five modules named for
                // their subject — `mod passport_wire_keys_tests {` and friends.
                if let Some((name, inline)) = module_declared(line) {
                    if inline && (name == "tests" || name.ends_with("_tests")) {
                        reasons.insert("an inline test module");
                    }
                    if !inline && name.ends_with("_tests") {
                        reasons.insert("a sibling test module");
                    }
                }
            }
            if !reasons.is_empty() {
                found.insert(
                    rel(&path),
                    reasons.into_iter().collect::<Vec<_>>().join(", "),
                );
            }
        }
    }
    found
}

#[test]
fn rule_7_tests_live_in_a_tests_directory() {
    hold(
        7,
        "a test lives in a `tests` directory, never beside or inside the source",
        &misplaced_tests(),
        INLINE_TESTS_BASELINE,
    );
}

// ---------------------------------------------------------------------------
// Rule 7 — no name inside a tests directory says `test`
// ---------------------------------------------------------------------------

/// Whether `name` has `test` or `tests` as one of its `_`-separated words.
fn has_test_word(name: &str) -> bool {
    name.split('_')
        .any(|word| word == "test" || word == "tests")
}

/// Every `tests` directory this standard reaches: those under a `src/`, and each
/// crate's and plugin's own `tests/`.
fn tests_dirs() -> Vec<PathBuf> {
    fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            if path.file_name().and_then(|n| n.to_str()) == Some("tests") {
                out.push(path.clone());
            }
            collect(&path, out);
        }
    }

    let root = workspace_root();
    let mut dirs = Vec::new();
    for group in [
        "crates",
        "plugins",
        "plugins/product-groups",
        "plugins/examples",
    ] {
        let Ok(entries) = fs::read_dir(root.join(group)) else {
            continue;
        };
        for entry in entries.flatten() {
            let krate = entry.path();
            let crate_tests = krate.join("tests");
            if crate_tests.is_dir() {
                dirs.push(crate_tests);
            }
            collect(&krate.join("src"), &mut dirs);
        }
    }
    dirs
}

/// The directory `tests` already says what the files in it are, so a name that
/// says it again is rule 12's fault applied to the test tree. `fixtures/` is the
/// exception: its files keep the names their upstream gave them, and the
/// Wycheproof corpora are called `*_test.json`.
fn names_that_say_test() -> Found {
    fn visit(dir: &Path, found: &mut Found) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.is_dir() {
                if name == "fixtures" {
                    continue;
                }
                if has_test_word(name) {
                    found.insert(rel(&path), "a directory named for what it is".to_owned());
                }
                visit(&path, found);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if has_test_word(stem) {
                    found.insert(rel(&path), "a file named for what it is".to_owned());
                }
            }
        }
    }

    let mut found = Found::new();
    for dir in tests_dirs() {
        visit(&dir, &mut found);
    }
    found
}

#[test]
fn rule_7_no_test_word_inside_tests() {
    hold(
        7,
        "no file or directory inside a `tests` directory has \
         `test` or `tests` as a word in its name",
        &names_that_say_test(),
        &[],
    );
}

// ---------------------------------------------------------------------------
// Rule 8 — every file opens with a module doc
// ---------------------------------------------------------------------------

const MODULE_DOCS_BASELINE: &[&str] = &[
    "crates/dpp-aas/src/product_groups/battery.rs",
    "crates/dpp-aas/src/product_groups/electronics.rs",
    "crates/dpp-aas/src/product_groups/textile.rs",
    "crates/dpp-crypto/src/keystore/migration.rs",
    "crates/dpp-crypto/src/keystore/rotation.rs",
    "crates/dpp-rules/src/canonical/hash.rs",
    "crates/dpp-vc/src/credential/builder.rs",
    "crates/dpp-vc/src/credential/revocation.rs",
    "crates/dpp-vc/src/credential/trust.rs",
    "crates/dpp-vc/src/credential/types.rs",
    "crates/dpp-vc/src/credential/verify.rs",
];

fn files_without_docs() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            let Some(src) = read_source(&path) else {
                continue;
            };
            let has_doc = src
                .lines()
                .take(3)
                .any(|l| l.trim_start().starts_with("//!"));
            if !has_doc {
                found.insert(rel(&path), String::new());
            }
        }
    }
    found
}

#[test]
fn rule_8_every_file_has_module_docs() {
    hold(
        8,
        "every file opens with a `//!` module doc",
        &files_without_docs(),
        MODULE_DOCS_BASELINE,
    );
}

// ---------------------------------------------------------------------------
// Rule 0 — imports point up the tier ladder
// ---------------------------------------------------------------------------

/// The tier of each top-level module in `dpp-domain`, per `CODE-LAYOUT.md` §1.
///
/// Only `dpp-domain` carries tiers today. The law is stated for this crate
/// because it is the one that grew a cycle, and adding a module to this table is
/// a deliberate act — an unlisted module is not silently exempt, it fails.
const TIERS: &[(&str, u8)] = &[
    // 1 vocabulary — names things, decides nothing.
    ("identifier", 1),
    // 2 value — value objects with no aggregate of their own.
    ("compliance", 2),
    ("credential", 2),
    ("disclosure", 2),
    ("document", 2),
    ("facility", 2),
    ("field_error", 2),
    ("localized_text", 2),
    ("manufacturer", 2),
    ("material", 2),
    ("operator", 2),
    ("personal_data", 2),
    ("plausibility", 2),
    ("seal", 2),
    ("status", 2),
    ("trusted_list", 2),
    // 3 reference — the embedded, data-driven registries.
    ("catalog", 3),
    ("instrument", 3),
    ("schemas", 3),
    // 4 composition — the shapes that bring the tiers below into one.
    ("calendar", 4),
    ("error", 4),
    ("passport", 4),
    ("product_group", 4),
    // 5 satellite — records that hang off an aggregate.
    ("eol", 5),
    ("graph", 5),
    ("product", 5),
    ("transfer", 5),
    ("unsold_goods", 5),
    // 6 policy — decides something.
    ("access", 6),
    ("lint", 6),
    ("validation", 6),
    // 7 boundary — traits the outside implements. Nothing may import it.
    ("ports", 7),
    // 8 adapter — an implementation of a port, shipped as a default for hosts.
    ("passthrough", 8),
];

fn tier_of(module: &str) -> Option<u8> {
    TIERS.iter().find(|(m, _)| *m == module).map(|(_, t)| *t)
}

/// Test files may reach anywhere: a test exercises the thing it covers from
/// outside, and the ladder is a statement about production dependencies.
fn is_test_file(path: &Path) -> bool {
    path.components().any(|c| c.as_os_str() == "tests")
}

#[test]
fn rule_0_tier_imports_point_up() {
    let root = workspace_root().join("crates/dpp-domain/src");

    // An unlisted module used to be skipped, which made the table's own doc
    // ("an unlisted module is not silently exempt, it fails") untrue — a new
    // top-level module would have been exempt from the ladder until somebody
    // noticed. Placing a module in a tier is the decision this rule exists to
    // force, so not deciding has to fail.
    let mut unlisted: Vec<String> = Vec::new();
    if let Ok(entries) = fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // `tests` is where the module's tests live (rule 7), not a module with a
            // tier of its own, and `test_support` is scaffolding (rule 9).
            if !matches!(name, "tests" | "test_support") && tier_of(name).is_none() {
                unlisted.push(name.to_owned());
            }
        }
    }
    assert!(
        unlisted.is_empty(),
        "\nCODE-LAYOUT.md rule 0 — these modules are not in the tier table:\n{}\n\n\
         Add each to `TIERS` with the tier it belongs in. A module with no tier \
         is not exempt from the ladder; it is undecided.\n",
        unlisted
            .iter()
            .map(|m| format!("  {m}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    hold(
        0,
        "imports may only point up the tier ladder",
        &upward_imports(),
        TIER_BASELINE,
    );
}

/// The files that import a module of a higher tier than their own.
fn upward_imports() -> Found {
    let mut breaches: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for ((own, target), files) in module_edges() {
        let (Some(from), Some(to)) = (tier_of(&own), tier_of(&target)) else {
            continue;
        };
        if to > from {
            for file in files {
                breaches
                    .entry(file)
                    .or_default()
                    .insert(format!("t{from} imports {target}(t{to})"));
            }
        }
    }
    breaches
        .into_iter()
        .map(|(file, what)| (file, what.into_iter().collect::<Vec<_>>().join(", ")))
        .collect()
}

// Empty. The ladder holds with no exceptions. Two things got it there: the
// `error` cycle was broken by splitting `field_error` out, and `schemas` was
// moved down to where its imports put it — it imports one module and sits second
// from the bottom of the graph — rather than left near the top, where a "policy"
// label had put it by hand.
const TIER_BASELINE: &[&str] = &[];

// ---------------------------------------------------------------------------
// Rule 11 — a concept that outgrew its file becomes a directory
// ---------------------------------------------------------------------------

/// Proxy, in the same sense rule 1's is. A test cannot tell whether two files
/// are one concept; it can tell that `gtin.rs` sits beside `gtin_check_digit.rs`,
/// which is what an outgrown concept looks like from outside.
fn outgrown_concepts() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut dirs = vec![dir];
        while let Some(d) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&d) else {
                continue;
            };
            let mut stems: Vec<(String, PathBuf)> = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("rs")
                    && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
                {
                    stems.push((stem.to_owned(), path.clone()));
                }
            }
            for (stem, path) in &stems {
                for (other, _) in &stems {
                    if other == stem || !other.starts_with(&format!("{stem}_")) {
                        continue;
                    }
                    found.insert(rel(path), format!("{other}.rs is part of it"));
                }
            }
        }
    }
    found
}

#[test]
fn rule_11_an_outgrown_concept_is_a_directory() {
    hold(
        11,
        "a concept spanning two files becomes a directory",
        &outgrown_concepts(),
        OUTGROWN_CONCEPT_BASELINE,
    );
}

// Empty since 2026-08-26: `catalog/instrument*.rs` became the `instrument/`
// module, which is exactly what this rule was asking for.
const OUTGROWN_CONCEPT_BASELINE: &[&str] = &[];

/// The second clause of rule 11: a module that has a directory keeps all of itself
/// inside it. A `foo.rs` beside a `foo/` reads as two concepts that share a name.
/// Not a proxy: the two names are the whole condition.
fn modules_beside_their_directory() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut dirs = vec![dir];
        while let Some(d) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&d) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                    continue;
                }
                let beside = path.with_extension("");
                if !beside.is_dir() {
                    continue;
                }
                found.insert(rel(&path), "its directory sits beside it".to_owned());
            }
        }
    }
    found
}

#[test]
fn rule_11_a_module_with_a_directory_is_a_directory() {
    hold(
        11,
        "a module with a directory is a directory: `foo.rs` never sits beside `foo/`",
        &modules_beside_their_directory(),
        MODULE_BESIDE_DIRECTORY_BASELINE,
    );
}

// Empty. Every `foo.rs` that sat beside a `foo/` moved into it, as `foo/mod.rs` and
// the parts it held.
const MODULE_BESIDE_DIRECTORY_BASELINE: &[&str] = &[];

// ---------------------------------------------------------------------------
// Rule 12 — a file never repeats the name of its directory
// ---------------------------------------------------------------------------

fn names_that_repeat() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(parent) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
            else {
                continue;
            };
            // `ghosts/ghost_archive.rs` repeats just as surely as
            // `battery/battery_data.rs`, so a plural directory is compared in
            // its singular form too.
            //
            // An exact match — `passport/passport.rs` — is the purest form of the
            // same fault, and the one clippy already reports as
            // `module_inception`. Six files here carried an `#[allow]` for it,
            // which is what a rule looks like when it is silenced rather than
            // kept.
            let singular = parent.strip_suffix('s').unwrap_or(parent);
            let repeats = stem == parent
                || stem == singular
                || stem.starts_with(&format!("{parent}_"))
                || stem.starts_with(&format!("{singular}_"));
            if !repeats {
                continue;
            }
            found.insert(rel(&path), format!("inside {parent}/"));
        }
    }
    found
}

#[test]
fn rule_12_no_name_repeats_its_directory() {
    hold(
        12,
        "a file never repeats the name of its directory",
        &names_that_repeat(),
        NAME_REPEATS_BASELINE,
    );
}

// `dpp-vocab` is another crate and its own pass. `dpp-domain` cleared this rule
// on 2026-08-26 when `gtin/` became the `identifier/` leaf.
const NAME_REPEATS_BASELINE: &[&str] = &["crates/dpp-vocab/src/register/register.rs"];

// ---------------------------------------------------------------------------
// Rule 13 — hyphens outside module paths, underscores inside
// ---------------------------------------------------------------------------

/// A directory under `src/` is a Rust identifier, and identifiers cannot contain
/// a hyphen — so the split is a language constraint rather than a preference.
/// Everything that is *not* a module path takes the hyphen: crate directories,
/// plugin directories, and the data directories beside them.
fn misplaced_hyphens() -> Found {
    let root = workspace_root();
    let mut found = Found::new();

    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            let relative = rel(&path);
            let Some((_, after_src)) = relative.split_once("/src/") else {
                continue;
            };
            if after_src.contains('-') {
                found.insert(relative, "hyphen in a module path".to_owned());
            }
        }
    }

    for group in [
        "crates",
        "plugins",
        "plugins/product-groups",
        "plugins/examples",
    ] {
        let Ok(entries) = fs::read_dir(root.join(group)) else {
            continue;
        };
        for entry in entries.flatten() {
            let krate = entry.path();
            if !krate.is_dir() {
                continue;
            }
            let name = krate.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.contains('_') {
                found.insert(rel(&krate), "underscore in a crate directory".to_owned());
            }
            let Ok(inner) = fs::read_dir(&krate) else {
                continue;
            };
            for sub in inner.flatten() {
                let path = sub.path();
                if !path.is_dir() {
                    continue;
                }
                let sub_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if matches!(
                    sub_name,
                    "src" | "tests" | "benches" | "examples" | "target"
                ) {
                    continue;
                }
                if sub_name.contains('_') {
                    found.insert(rel(&path), "underscore in a data directory".to_owned());
                }
            }
        }
    }
    found
}

#[test]
fn rule_13_hyphens_outside_module_paths() {
    hold(
        13,
        "hyphens outside module paths, underscores inside",
        &misplaced_hyphens(),
        HYPHEN_BASELINE,
    );
}

const HYPHEN_BASELINE: &[&str] = &[];

// ---------------------------------------------------------------------------
// Rule 14 — an error lives in an error.rs
// ---------------------------------------------------------------------------

fn misplaced_errors() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        for path in files {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            // An `error/` directory satisfies the rule exactly as an `error.rs`
            // does — the point is that a module's failure modes sit in one known
            // place, not that the place is a single file. A crate-wide error
            // surface outgrows one file and rule 11 then requires the directory,
            // so demanding the file here would put two rules in contradiction.
            let in_error_dir = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                == Some("error");
            if name == "error.rs" || in_error_dir || is_test_file(&path) {
                continue;
            }
            let Some(src) = read_source(&path) else {
                continue;
            };
            let errors: Vec<String> = public_types(&src)
                .into_iter()
                .filter(|name| name.ends_with("Error"))
                .collect();
            if !errors.is_empty() {
                found.insert(rel(&path), errors.join(", "));
            }
        }
    }
    found
}

#[test]
fn rule_14_errors_live_in_error_rs() {
    hold(
        14,
        "an error type lives in an error.rs",
        &misplaced_errors(),
        ERROR_PLACEMENT_BASELINE,
    );
}

const ERROR_PLACEMENT_BASELINE: &[&str] = &[
    "crates/dpp-aas/src/builder/environment.rs",
    "crates/dpp-crypto/src/jades/header.rs",
    "crates/dpp-domain/src/schemas/lens/transform.rs",
    "crates/dpp-domain/src/schemas/lens/upcast_error.rs",
    "crates/dpp-domain/src/schemas/registration_error.rs",
    "crates/dpp-rules/src/bundle/types.rs",
];

// ---------------------------------------------------------------------------
// Rule 15 — a shared thing lives at the nearest common parent of its users
// ---------------------------------------------------------------------------

/// Directory names that assert "several of my siblings use these".
///
/// A roster, unlike the crate discovery elsewhere in this file, because the claim
/// is *semantic*: no directory listing reveals that a module is meant to be
/// shared. `enums` was on it until that bucket was dissolved on 2026-08-26 —
/// nine enums, of which one was actually shared.
const SHARED_BUCKETS: &[&str] = &["common", "shared"];

fn lonely_shared_types() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut dirs = vec![dir];
        while let Some(d) = dirs.pop() {
            let Ok(entries) = fs::read_dir(&d) else {
                continue;
            };
            let children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            for path in &children {
                if path.is_dir() {
                    dirs.push(path.clone());
                }
            }
            for bucket in &children {
                let name = bucket.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !bucket.is_dir() || !SHARED_BUCKETS.contains(&name) {
                    continue;
                }
                let mut bucket_files = Vec::new();
                find_rs_files(bucket, &mut bucket_files);

                // Each sibling of the bucket is one candidate user, and it counts
                // once however many times it mentions the type. Counting textual
                // occurrences instead would let a single sibling that imports a
                // type and then names it in one field look like two users, which
                // is exactly the false "shared" this rule exists to catch.
                //
                // Tests do not count: a fixture reaching for a type is not a
                // sibling depending on it. Neither does a `mod.rs` — re-exporting
                // a type is indexing it, not using it, and counting the index
                // would let every bucket in the tree look shared by one hop.
                let mut sibling_srcs: Vec<String> = Vec::new();
                for sibling in &children {
                    if sibling == bucket {
                        continue;
                    }
                    let mut sfiles = Vec::new();
                    if sibling.is_dir() {
                        find_rs_files(sibling, &mut sfiles);
                    } else {
                        sfiles.push(sibling.clone());
                    }
                    let mut joined = String::new();
                    for f in sfiles {
                        if is_test_file(&f)
                            || f.file_name().and_then(|n| n.to_str()) == Some("mod.rs")
                        {
                            continue;
                        }
                        if let Some(s) = read_source(&f) {
                            joined.push_str(&s);
                        }
                    }
                    sibling_srcs.push(joined);
                }

                for file in bucket_files {
                    if is_test_file(&file) {
                        continue;
                    }
                    let Some(src) = read_source(&file) else {
                        continue;
                    };
                    let lonely: Vec<String> = public_types(&src)
                        .into_iter()
                        .filter_map(|name| {
                            let uses = sibling_srcs.iter().filter(|s| s.contains(&name)).count();
                            (uses < 2).then(|| format!("{name} used by {uses}"))
                        })
                        .collect();
                    if !lonely.is_empty() {
                        found.insert(rel(&file), lonely.join(", "));
                    }
                }
            }
        }
    }
    found
}

#[test]
fn rule_15_shared_means_shared() {
    hold(
        15,
        "a type in a shared bucket needs at least two users",
        &lonely_shared_types(),
        SHARED_BUCKET_BASELINE,
    );
}

const SHARED_BUCKET_BASELINE: &[&str] = &["crates/dpp-rules/src/common/date/calendar_date.rs"];

/// The second half of rule 15: one name means one type in a crate. Two files that
/// declare the same public name are one concept with two homes, or two concepts a
/// reader of a call site cannot tell apart.
fn types_declared_twice() -> Found {
    let mut found = Found::new();
    for dir in governed_src_dirs() {
        let mut files = Vec::new();
        find_rs_files(&dir, &mut files);
        let mut homes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for path in files {
            if is_test_file(&path) {
                continue;
            }
            for name in public_types(&read_source(&path).unwrap_or_default()) {
                homes.entry(name).or_default().insert(rel(&path));
            }
        }
        for (name, homes) in homes.iter().filter(|(_, homes)| homes.len() > 1) {
            for home in homes {
                found.insert(
                    home.clone(),
                    format!("`{name}` is declared in another file too"),
                );
            }
        }
    }
    found
}

#[test]
fn rule_15_one_name_is_one_type() {
    hold(
        15,
        "two files of a crate never declare the same public type name",
        &types_declared_twice(),
        &[],
    );
}

// ---------------------------------------------------------------------------
// The markers
// ---------------------------------------------------------------------------

type Finder = fn() -> Found;

/// What finds the files that break each rule a marker can name.
const FINDERS: &[(u8, Finder)] = &[
    (0, upward_imports),
    (1, crowded_files),
    (4, long_tests_files),
    (6, loose_root_files),
    (7, misplaced_tests),
    (7, names_that_say_test),
    (8, files_without_docs),
    (11, outgrown_concepts),
    (11, modules_beside_their_directory),
    (12, names_that_repeat),
    (13, misplaced_hyphens),
    (14, misplaced_errors),
    (15, lonely_shared_types),
    (15, types_declared_twice),
];

/// A marker excuses one file from one rule, for as long as the file breaks it. One that
/// names no rule used to excuse its file from all of them, and one nothing needs any more
/// would let the next violation through.
#[test]
fn every_marker_names_a_rule_the_file_breaks() {
    let mut broken: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
    for (rule, find) in FINDERS {
        broken.entry(*rule).or_default().extend(find().into_keys());
    }
    let mut files = Vec::new();
    for dir in governed_src_dirs().into_iter().chain(tests_dirs()) {
        find_rs_files(&dir, &mut files);
    }
    // A `tests` directory under `src/` is reached from both.
    let files: BTreeSet<PathBuf> = files.into_iter().collect();

    let mut faults = Vec::new();
    for path in files {
        let src = read_source(&path).unwrap_or_default();
        let path = rel(&path);
        for marker in markers(&src) {
            match rule_named(marker) {
                None => faults.push(format!("{path}: names no rule, or gives no reason")),
                Some(rule) if !broken.get(&rule).is_some_and(|files| files.contains(&path)) => {
                    faults.push(format!("{path}: does not break rule {rule}"));
                }
                Some(_) => {}
            }
        }
    }
    assert!(
        faults.is_empty(),
        "\nThese markers excuse nothing. Write `{DEVIATION_MARKER}(rule N): <reason>`, one line \
         for each rule, and take out what is no longer needed:\n{}\n",
        faults.join("\n")
    );
}

#[test]
fn a_marker_names_its_rule_and_its_reason() {
    assert_eq!(
        rule_named("// LAYOUT-DEVIATION(rule 15): used elsewhere"),
        Some(15)
    );
    for unnamed in [
        "// LAYOUT-DEVIATION: used elsewhere",
        "// LAYOUT-DEVIATION(rule 15):",
        "// LAYOUT-DEVIATION(rule): used elsewhere",
        "// LAYOUT-DEVIATION(rule fifteen): used elsewhere",
    ] {
        assert_eq!(rule_named(unnamed), None, "{unnamed}");
    }
}

/// Every path in a use tree: `a::{b, c::{self, D}}` is `a::b`, `a::c::self` and `a::c::D`.
fn paths_in(prefix: &str, tree: &str, out: &mut Vec<String>) {
    let mut depth = 0;
    let mut start = 0;
    for (at, c) in tree.char_indices().chain([(tree.len(), ',')]) {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                let part = tree[start..at].trim();
                start = at + 1;
                match part.split_once('{') {
                    Some((head, inner)) => {
                        let inner = inner.trim_end().strip_suffix('}').unwrap_or(inner);
                        paths_in(&format!("{prefix}{}", head.trim()), inner, out);
                    }
                    None if part.is_empty() => {}
                    None => out.push(format!("{prefix}{part}")),
                }
            }
            _ => {}
        }
    }
}

/// The text up to the brace that closes the one `text` begins with.
fn braced(text: &str) -> &str {
    let mut depth = 0;
    let end = text.find(|c| {
        depth += i32::from(c == '{') - i32::from(c == '}');
        depth == 0
    });
    &text[1..end.unwrap_or(text.len())]
}

/// Code without its comments and its string literals: `"crate::a"` is a text, and names no
/// module.
fn without_texts(code: &str) -> String {
    let mut kept = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = rest.find(['"', '\'', '/']) {
        kept.push_str(&rest[..at]);
        rest = &rest[at..];
        let quote = ["'\"'", "'\\\"'", "'\\''"]
            .into_iter()
            .find(|quote| rest.starts_with(quote));
        let skipped = if rest.starts_with("//") {
            rest.find('\n')
        } else if rest.starts_with("/*") {
            block_comment_length(rest)
        } else if let Some(quote) = quote {
            Some(quote.len())
        } else if rest.starts_with('"') {
            string_length(&kept, rest)
        } else {
            kept.push_str(&rest[..1]);
            Some(1)
        };
        rest = &rest[skipped.unwrap_or(rest.len())..];
    }
    kept.push_str(rest);
    kept
}

/// How long the block comment at the start of `text` is. One comment may hold another, and
/// ends only after it.
fn block_comment_length(text: &str) -> Option<usize> {
    let (mut depth, mut at) = (0, 0);
    while let Some(next) = text[at..].find(['/', '*']) {
        at += next;
        if text[at..].starts_with("/*") {
            depth += 1;
            at += 2;
        } else if text[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return Some(at);
            }
        } else {
            at += 1;
        }
    }
    None
}

/// How long the string literal at the start of `text` is, given what stands `before` it: a
/// raw string ends at its own number of `#`, and any other at a quote no `\` escapes.
fn string_length(before: &str, text: &str) -> Option<usize> {
    let marks = before.len() - before.trim_end_matches('#').len();
    if before.trim_end_matches('#').ends_with('r') {
        let end = format!("\"{}", "#".repeat(marks));
        return text[1..].find(&end).map(|at| at + 1 + end.len());
    }
    let mut escaped = false;
    let end = text[1..].find(|c| {
        let closes = c == '"' && !escaped;
        escaped = c == '\\' && !escaped;
        closes
    });
    end.map(|at| at + 2)
}

/// The names directly below the crate root that a file's code uses, however it writes the
/// path: `crate::a`, `crate::{a::B, C}`, or as many `super::` as lead to the root.
/// `depth` is how many modules below the root the file is.
///
/// The scan used to read `crate::a` alone, and an import of a higher tier inside a
/// `use crate::{…}` passed for four months.
fn names_below_the_root(code: &str, depth: usize) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for root in ["crate::".to_owned(), "super::".repeat(depth)] {
        for (at, _) in code.match_indices(&root) {
            // `other_crate::a` is another crate's path, and a longer run of `super::` is
            // read from its start.
            if code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':') {
                continue;
            }
            let path = code[at + root.len()..].trim_start();
            let mut paths = Vec::new();
            if path.starts_with('{') {
                paths_in("", braced(path), &mut paths);
            } else {
                paths.push(path.to_owned());
            }
            names.extend(paths.iter().map(|path| {
                path.chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<String>()
            }));
        }
    }
    names
}

/// The module behind each name `lib.rs` re-exports: `crate::Gtin` is `identifier`'s.
fn re_exports(lib: &str) -> BTreeMap<String, String> {
    let code = code_lines(lib).join("\n");
    let mut names = BTreeMap::new();
    for statement in code.split("pub use ").skip(1) {
        let mut paths = Vec::new();
        paths_in("", statement.split(';').next().unwrap_or(""), &mut paths);
        for path in paths {
            let path = path.strip_prefix("crate::").unwrap_or(&path);
            let (Some(module), Some(item)) = (path.split("::").next(), path.split("::").last())
            else {
                continue;
            };
            let name = item.split_whitespace().last().unwrap_or(item);
            names.insert(name.to_owned(), module.trim().to_owned());
        }
    }
    names
}

/// Every production import edge between two top-level `dpp-domain` modules, with the
/// files that make it.
///
/// Test files are excluded on purpose: a test reaches for whatever it needs to
/// exercise the thing it covers, and the ladder is a statement about production
/// dependencies. Including them would report cycles that do not exist at
/// runtime — measured on 2026-08-26, two of the three apparent cycles in this
/// crate were `tests.rs` files.
///
/// A name that is neither a module nor a re-export fails: a scan that skips what it
/// cannot place stops checking the day someone writes a new form.
fn module_edges() -> BTreeMap<(String, String), BTreeSet<String>> {
    let root = workspace_root().join("crates/dpp-domain/src");
    let re_exported = re_exports(&read_source(&root.join("lib.rs")).expect("lib.rs"));
    let mut files = Vec::new();
    find_rs_files(&root, &mut files);

    let mut edges: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut unplaced = Vec::new();
    for path in files {
        if is_test_file(&path) {
            continue;
        }
        let Some(src) = read_source(&path) else {
            continue;
        };
        let relative = rel(&path);
        let Some(rest) = relative.strip_prefix("crates/dpp-domain/src/") else {
            continue;
        };
        // The file's own module is the first path component under `src/`; `lib.rs` sits
        // above the ladder, and scaffolding (rule 9) beside it.
        let Some((own, _)) = rest.split_once('/') else {
            continue;
        };
        if tier_of(own).is_none() {
            continue;
        }
        let depth = rest.split('/').filter(|part| *part != "mod.rs").count();
        for name in names_below_the_root(&without_texts(&src), depth) {
            let target = if tier_of(&name).is_some() {
                name
            } else if let Some(module) = re_exported.get(&name) {
                module.clone()
            } else {
                unplaced.push(format!("{relative}: `{name}`"));
                continue;
            };
            if target != own {
                edges
                    .entry((own.to_owned(), target))
                    .or_default()
                    .insert(relative.clone());
            }
        }
    }
    assert!(
        unplaced.is_empty(),
        "names below the crate root that are neither a module of the tier table nor \
         re-exported by lib.rs:\n{}",
        unplaced.join("\n")
    );
    edges
}

#[test]
fn an_import_is_seen_however_it_is_written() {
    let names = |code, depth| {
        names_below_the_root(code, depth)
            .into_iter()
            .collect::<Vec<_>>()
    };
    assert_eq!(names("use crate::lint::LintResult;", 2), ["lint"]);
    assert_eq!(
        names(
            "use crate::{\n    lint::LintResult,\n    seal::{self, Mode},\n    Gtin,\n};",
            2
        ),
        ["Gtin", "lint", "seal"]
    );
    assert_eq!(names("use super::super::lint::A;", 2), ["lint"]);
    assert_eq!(names("use super::super::{lint::A, B};", 2), ["B", "lint"]);
    assert_eq!(names("fn a(b: crate::seal::Mode) {}", 1), ["seal"]);
    assert!(names("use super::sibling::A;\nuse other_crate::lint::B;", 2).is_empty());

    let texts = "let a = \"crate::x\"; // crate::x\nlet b = r#\"\"crate::x\"\"#; /* a /* b */ crate::x */\n\
                 let c = \"\\\"crate::x\"; let d = ('\"', '\\'', 'e); crate::lint::A;";
    assert_eq!(names(&without_texts(texts), 2), ["lint"]);

    let exports = re_exports(
        "pub use crate::{\n    identifier::{Gtin, GtinError},\n    status::PassportStatus as Status,\n};\npub use ports::archive::ArchivedVersion;",
    );
    let module_of = |name: &str| exports.get(name).map(String::as_str);
    assert_eq!(module_of("Gtin"), Some("identifier"));
    assert_eq!(module_of("Status"), Some("status"));
    assert_eq!(module_of("ArchivedVersion"), Some("ports"));
}

#[test]
fn rule_0_module_graph_is_acyclic() {
    let edges: BTreeSet<(String, String)> = module_edges().into_keys().collect();
    let mut remaining: BTreeSet<String> = TIERS.iter().map(|(m, _)| (*m).to_owned()).collect();

    // Kahn, from the leaves up: drop any module that no longer depends on
    // anything still in the set, and repeat. Whatever cannot be dropped is in a
    // cycle, or depends on one.
    loop {
        let leaves: Vec<String> = remaining
            .iter()
            .filter(|m| {
                !edges
                    .iter()
                    .any(|(src, dst)| src == *m && remaining.contains(dst))
            })
            .cloned()
            .collect();
        if leaves.is_empty() {
            break;
        }
        for leaf in leaves {
            remaining.remove(&leaf);
        }
    }

    if remaining.is_empty() {
        return;
    }

    let mut detail = String::new();
    for m in &remaining {
        let deps: Vec<&str> = edges
            .iter()
            .filter(|(src, dst)| src == m && remaining.contains(dst))
            .map(|(_, dst)| dst.as_str())
            .collect();
        detail.push_str(&format!("  {m} -> {}\n", deps.join(", ")));
    }
    panic!(
        "\nCODE-LAYOUT.md rule 0 — these modules form an import cycle:\n\n{detail}\n\
         A cycle passes the tier check whenever both modules sit in the same tier, \
         so direction alone does not catch it. It usually means one module is two \
         things at different levels — `error` was, until `field_error` was split \
         out of it on 2026-08-26.\n"
    );
}
