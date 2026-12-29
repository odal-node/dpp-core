//! Drift tripwire: every conformance oracle that pins a dependency is watched for
//! updates, or `.github/dependabot.yml` says why it is not.
//!
//! # Why this needs a test rather than care
//!
//! An oracle that nothing watches keeps passing. It judges with the release it was
//! written against, and nobody hears that a later one found more. Three oracles sat in
//! that state without an entry and without a reason, while the file listed the reasons
//! for others.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The files in which an oracle pins what it runs, one for each ecosystem in use.
const MANIFESTS: [&str; 4] = ["package.json", "pom.xml", "go.mod", "requirements.txt"];

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR is crates/dpp-tests.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/dpp-tests sits two levels below the workspace root")
        .to_path_buf()
}

/// The names of the oracles' folders that hold a manifest.
fn oracles_with_a_manifest() -> BTreeSet<String> {
    let folder = workspace_root().join(".github/oracle");
    fs::read_dir(&folder)
        .unwrap_or_else(|e| panic!("read {}: {e}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| MANIFESTS.iter().any(|name| path.join(name).is_file()))
        .map(|path| {
            let name = path.file_name().expect("a folder name");
            name.to_str().expect("a UTF-8 name").to_owned()
        })
        .collect()
}

/// The oracles the file names, as `(watched, explained)`: in an entry, or in a comment.
fn named_oracles(dependabot: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut watched, mut explained) = (BTreeSet::new(), BTreeSet::new());
    for line in dependabot.lines().map(str::trim) {
        let into = if line.starts_with('#') {
            &mut explained
        } else {
            &mut watched
        };
        for rest in line.split(".github/oracle/").skip(1) {
            let name = rest.split(['`', '"']).next().unwrap_or_default();
            into.insert(name.to_owned());
        }
    }
    (watched, explained)
}

#[test]
fn every_oracle_is_watched_or_has_a_reason() {
    let path = workspace_root().join(".github/dependabot.yml");
    let dependabot = fs::read_to_string(&path).expect("read dependabot.yml");
    let (watched, explained) = named_oracles(&dependabot);
    let oracles = oracles_with_a_manifest();
    assert!(
        !oracles.is_empty(),
        "no oracle found, so nothing was checked"
    );

    let both: Vec<_> = watched.intersection(&explained).collect();
    assert!(
        both.is_empty(),
        "watched, and listed as not watched: {both:?}"
    );

    let named: BTreeSet<_> = watched.union(&explained).cloned().collect();
    let silent: Vec<_> = oracles.difference(&named).collect();
    assert!(
        silent.is_empty(),
        "neither watched nor listed with a reason in .github/dependabot.yml: {silent:?}"
    );
    let gone: Vec<_> = named.difference(&oracles).collect();
    assert!(
        gone.is_empty(),
        "named in .github/dependabot.yml, and no such oracle: {gone:?}"
    );
}
