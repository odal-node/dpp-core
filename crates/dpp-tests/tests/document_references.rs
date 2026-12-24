//! A document names only things that exist.
//!
//! A README or a page under `docs/` goes stale without a sound: a file moves, a method is
//! renamed, and the sentence about it still reads well. This holds what can be held without
//! understanding the sentence:
//!
//! - a relative link leads to a file, and its `#section` to a heading of that file;
//! - a repository path in a code span (`crates/…`, `docs/…`, `scripts/…`) exists;
//! - a `Type::item` in a code span names a type of this workspace that has the item, or a type
//!   listed in [`OUTSIDE`];
//! - a long snake_case name, as a test has, is somewhere in the sources.
//!
//! # What this cannot prove
//!
//! That a sentence is **true**. A page can name the right method and describe it wrongly, or
//! leave out half of what a crate does. Reading the page against the code finds that, and a
//! release does it (`docs/governance/RELEASE.md`).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Pages that record what was true on a day, and so may name what is gone since.
const RECORDS: &[&str] = &[
    "CHANGELOG.md",
    "docs/governance/BENCH-STUDIES.md",
    "docs/governance/FUZZ-STUDIES.md",
    "docs/governance/releases/",
];

/// Types the documents name that are not defined in this workspace.
const OUTSIDE: &[&str] = &["Instant", "Store", "SystemTime"];

/// Code spans that read like a path and are not one: a branch name, and a file name with the
/// version left open.
const NOT_PATHS: &[&str] = &[
    "docs/governance/releases/vX.Y.Z.md",
    "docs/wasm-target-guide",
];

/// Names a derive or a blanket implementation gives a type, so that no source has them.
const DERIVED: &[&str] = &["default", "clone", "from", "try_from", "to_string", "parse"];

/// The directories a path in a code span is held to. Anything else in a span that has a
/// slash is a route, a media type or a path in somebody else's repository.
const TOP_LEVEL: &[&str] = &[
    ".github/",
    ".greptile/",
    "crates/",
    "docs/",
    "fuzz/",
    "plugin-conformance/",
    "plugins/",
    "scripts/",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("the workspace root")
}

/// Every file under `dir`, without build output and other checkouts.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a directory") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if !["target", "node_modules", ".git", ".claude"].contains(&name.as_str()) {
                walk(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

/// What the sources define, as far as a document can be held to it.
struct Sources {
    /// Every identifier in every source and configuration file.
    words: HashSet<String>,
    /// For each type, the identifiers of the files that declare or implement it.
    types: BTreeMap<String, HashSet<String>>,
}

fn identifiers(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .filter(|word| !word.is_empty())
}

/// The types a line declares or implements.
fn types_of(line: &str) -> Vec<String> {
    let line = line.trim_start();
    let line = line.strip_prefix("pub ").unwrap_or(line);
    let line = match line.strip_prefix("pub(") {
        Some(rest) => rest.split_once(") ").map_or(line, |(_, after)| after),
        None => line,
    };
    for keyword in ["struct ", "enum ", "trait ", "type "] {
        if let Some(rest) = line.strip_prefix(keyword) {
            return identifiers(rest).take(1).map(str::to_owned).collect();
        }
    }
    if line.starts_with("impl") {
        return identifiers(line)
            .filter(|word| word.starts_with(|c: char| c.is_ascii_uppercase()))
            .map(str::to_owned)
            .collect();
    }
    Vec::new()
}

impl Sources {
    fn read(files: &[PathBuf]) -> Self {
        let mut words = HashSet::new();
        let mut types: BTreeMap<String, HashSet<String>> = BTreeMap::new();
        for file in files {
            let extension = file.extension().and_then(|e| e.to_str()).unwrap_or("");
            let named = file.file_name().is_some_and(|name| name == "justfile");
            if !named
                && !["rs", "toml", "wit", "sh", "yml", "yaml", "java", "py"].contains(&extension)
            {
                continue;
            }
            let Ok(text) = fs::read_to_string(file) else {
                continue;
            };
            let here: HashSet<String> = identifiers(&text).map(str::to_owned).collect();
            if extension == "rs" {
                for name in text.lines().flat_map(types_of) {
                    types.entry(name).or_default().extend(here.iter().cloned());
                }
            }
            words.extend(here);
        }
        Self { words, types }
    }
}

/// The anchor GitHub gives a heading.
fn anchor(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// The lines of a document outside its fenced blocks, with their numbers.
fn prose(text: &str) -> Vec<(usize, &str)> {
    let mut fenced = false;
    let mut lines = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let start = line.trim_start().trim_start_matches("> ");
        if start.starts_with("```") {
            fenced = !fenced;
        } else if !fenced {
            lines.push((index + 1, line));
        }
    }
    lines
}

fn anchors(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (_, line) in prose(text) {
        if let Some((_, rest)) = line.split_once("<a id=\"") {
            found.extend(rest.split_once('"').map(|(id, _)| id.to_owned()));
        }
        let heading = line.trim_start_matches('#');
        if heading.len() < line.len() && heading.starts_with(' ') {
            let base = anchor(heading);
            let mut name = base.clone();
            let mut again = 0;
            while !found.insert(name) {
                again += 1;
                name = format!("{base}-{again}");
            }
        }
    }
    found
}

fn code_spans(line: &str) -> Vec<&str> {
    line.split('`').skip(1).step_by(2).collect()
}

fn link_targets(line: &str) -> Vec<&str> {
    let mut rest = line;
    let mut found = Vec::new();
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        if let Some(end) = rest.find(')') {
            found.push(&rest[..end]);
        }
    }
    found
}

/// What is wrong with one link of the document at `from`, if anything.
fn link_defect(from: &Path, own: &str, target: &str) -> Option<String> {
    if target.contains("://") || target.starts_with("mailto:") {
        return None;
    }
    let (path, section) = target.split_once('#').unwrap_or((target, ""));
    let text = if path.is_empty() {
        own.to_owned()
    } else {
        let file = from.parent().unwrap().join(path);
        if !file.exists() {
            return Some(format!("the link `{target}` leads to no file"));
        }
        if section.is_empty() || file.extension().is_none_or(|e| e != "md") {
            return None;
        }
        fs::read_to_string(&file).expect("a document")
    };
    (!section.is_empty() && !anchors(&text).contains(section))
        .then(|| format!("the link `{target}` leads to no section"))
}

/// What is wrong with one code span, if anything.
fn span_defect(root: &Path, sources: &Sources, span: &str) -> Option<String> {
    if TOP_LEVEL.iter().any(|top| span.starts_with(top)) {
        let path = span.split([':', '#']).next().unwrap();
        let placeholder = path.contains(['{', '<', '*', '…', ' ', '$']);
        // What a build writes is there only after one.
        let built = path.split('/').any(|part| part == "target");
        return (!placeholder && !built && !NOT_PATHS.contains(&path) && !root.join(path).exists())
            .then(|| format!("the path `{span}` does not exist"));
    }
    let name = span.split(['(', '<', ' ', '{']).next().unwrap();
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')
    {
        return None;
    }
    let segments: Vec<&str> = name.split("::").collect();
    if let [.., owner, item] = segments[..]
        && owner.starts_with(|c: char| c.is_ascii_uppercase())
        && !item.is_empty()
    {
        if OUTSIDE.contains(&owner) || DERIVED.contains(&item) {
            return None;
        }
        return match sources.types.get(owner) {
            None => Some(format!("`{span}`: there is no type `{owner}`")),
            Some(names) => {
                (!names.contains(item)).then(|| format!("`{span}`: `{owner}` has no `{item}`"))
            }
        };
    }
    let long = name.matches('_').count() >= 4 && !name.contains("::");
    (long && name == name.to_lowercase() && !sources.words.contains(name))
        .then(|| format!("`{span}` is in no source file"))
}

fn defects(root: &Path, sources: &Sources, document: &Path, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in prose(text) {
        let links = link_targets(line)
            .into_iter()
            .filter_map(|target| link_defect(document, text, target));
        let spans = code_spans(line)
            .into_iter()
            .filter_map(|span| span_defect(root, sources, span));
        found.extend(links.chain(spans).map(|defect| {
            let name = document.strip_prefix(root).unwrap_or(document).display();
            format!("{name}:{number}: {defect}")
        }));
    }
    found
}

fn workspace() -> (PathBuf, Vec<PathBuf>) {
    let root = workspace_root();
    let mut files = Vec::new();
    walk(&root, &mut files);
    (root, files)
}

#[test]
fn a_document_names_only_what_exists() {
    let (root, files) = workspace();
    let sources = Sources::read(&files);
    let mut read = 0;
    let mut found = Vec::new();
    for document in &files {
        let name = document.strip_prefix(&root).unwrap().to_string_lossy();
        if !name.ends_with(".md") || RECORDS.iter().any(|record| name.starts_with(record)) {
            continue;
        }
        read += 1;
        let text = fs::read_to_string(document).expect("a document");
        found.extend(defects(&root, &sources, document, &text));
    }
    assert!(read > 40, "only {read} documents were found");
    assert!(found.is_empty(), "\n{}\n", found.join("\n"));
}

/// Every defect this is for, planted, and a line of each kind that is right.
#[test]
fn each_kind_of_stale_reference_is_found() {
    let (root, files) = workspace();
    let sources = Sources::read(&files);
    let document = root.join("docs/README.md");
    let check = |line: &str| defects(&root, &sources, &document, line);

    for stale in [
        "[a page](architecture/NO-SUCH-PAGE.md)",
        "[a section](architecture/IDENTITY.md#no-such-section)",
        "`crates/dpp-domain/src/no_such_file.rs`",
        "`Passport::no_such_method_here`",
        "`NoSuchTypeHere::passport_default()`",
        // Written in two pieces, since this file is a source too.
        &format!("`{}{}`", "a_test_nobody_", "ever_wrote_here"),
    ] {
        assert_eq!(check(stale).len(), 1, "not found: {stale}");
    }
    for right in [
        "[a page](architecture/IDENTITY.md)",
        "[a section](architecture/IDENTITY.md#the-fetch-contract)",
        "[elsewhere](https://example.com/no-such-page)",
        "`crates/dpp-domain/src/lib.rs`",
        "`crates/dpp-domain/schemas/<product-group>/v<version>.json`",
        "`Passport::transition_to(PassportStatus::Published)`",
        "`a_document_names_only_what_exists`",
        "```text\n`crates/no-such-crate/`\n```",
    ] {
        assert_eq!(check(right), Vec::<String>::new(), "refused: {right}");
    }
}
