//! A product group's rules live in that group's own files.
//!
//! A shared module that knows one group's fields or obligations makes every group depend
//! on it, and a change for one group lands in a file all of them share. So a file either
//! belongs to one group and names no other, or it is shared and names none. A shared file
//! may name groups for one purpose only: to list them, or to pick one and hand over to it.
//! Those files are in [`DISPATCH`], each with what it does.
//!
//! What is read is code, in `src/` of every crate and plugin: comments and tests are not.
//! A name counts as a word of an identifier or of a text, so `BatteryData`,
//! `battery_type` and `"battery"` all name the battery.
//!
//! The gate cannot tell handing over from deciding. That is for whoever adds an entry to
//! the list, and for the review of it.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Each group, with every word that names it.
const GROUPS: &[(&str, &[&str])] = &[
    ("aluminium", &["aluminium"]),
    ("battery", &["battery", "batteries"]),
    ("construction", &["construction"]),
    ("detergent", &["detergent", "detergents"]),
    ("electronics", &["electronics"]),
    ("furniture", &["furniture"]),
    ("mattress", &["mattress", "mattresses"]),
    ("steel", &["steel"]),
    ("textile", &["textile", "textiles"]),
    ("toy", &["toy", "toys"]),
    ("tyre", &["tyre", "tyres"]),
];

/// Directories that belong to one group under a name that is not the group's.
const OWNED: &[(&str, &str)] = &[
    // The calculators of the Battery Regulation: Art. 7, and Art. 8 with its shares.
    ("crates/dpp-calc/src/co2e/cfb/", "battery"),
    ("crates/dpp-calc/src/recycled_content/", "battery"),
    // The Commission has published its semantic model for batteries alone.
    ("crates/dpp-registry/src/semantic/", "battery"),
];

/// Shared files that list the groups or pick one, and what each of them does.
const DISPATCH: &[(&str, &str)] = &[
    (
        "crates/dpp-aas/src/product_groups/bindings.rs",
        "lists each group's submodel template",
    ),
    (
        "crates/dpp-aas/src/product_groups/dispatch.rs",
        "hands a group's data to its mapper",
    ),
    (
        "crates/dpp-calc/src/ruleset_registry/status/map.rs",
        "puts the groups' entries together",
    ),
    (
        "crates/dpp-domain/src/calendar/obligation_calendar.rs",
        "lists the schedules that rule modules publish",
    ),
    (
        "crates/dpp-domain/src/catalog/product_group.rs",
        "lists the manifest of each group",
    ),
    (
        "crates/dpp-domain/src/instrument/catalog.rs",
        "lists the acts, some of which are named for a group",
    ),
    (
        "crates/dpp-domain/src/lint/dispatch.rs",
        "hands a group's data to its checks",
    ),
    (
        "crates/dpp-domain/src/passthrough/registry.rs",
        "registers each group's strategy",
    ),
    (
        "crates/dpp-domain/src/product_group/data/product_group_data.rs",
        "the union of the groups' data, which asks each its questions",
    ),
    (
        "crates/dpp-domain/src/product_group/group.rs",
        "the names of the groups",
    ),
    (
        "crates/dpp-domain/src/schemas/embedded.rs",
        "lists every schema file",
    ),
    (
        "crates/dpp-domain/src/schemas/lens/builtin/catalogue.rs",
        "puts the groups' lenses together",
    ),
    (
        "crates/dpp-domain/src/test_support/passport.rs",
        "a sample passport is of some group",
    ),
    (
        "crates/dpp-registry/src/product_groups/code.rs",
        "the registry's own codes for the groups",
    ),
    (
        "crates/dpp-vocab/src/register/register.rs",
        "lists the vocabulary records, some of which are named for a group",
    ),
];

/// Files of one group whose code has a word that is another group's name and does not mean
/// that group.
const OTHER_MEANING: &[(&str, &str, &str)] = &[
    (
        "crates/dpp-rules/src/batteries/chemistry/names.rs",
        "aluminium",
        "a metal in the full name of a chemistry",
    ),
    (
        "crates/dpp-calc/src/repairability_index/calculator.rs",
        "battery",
        "a part of a phone",
    ),
    (
        "crates/dpp-calc/src/repairability_index/parameters.rs",
        "battery",
        "a part of a phone",
    ),
    (
        "crates/dpp-calc/src/repairability_index/thresholds.rs",
        "battery",
        "a part of a phone",
    ),
    (
        "crates/dpp-domain/src/product_group/data/electronics/priority_part_scores.rs",
        "battery",
        "a part of a phone",
    ),
    (
        "crates/dpp-domain/src/product_group/data/toy.rs",
        "battery",
        "whether a toy has one inside",
    ),
    (
        "crates/dpp-domain/src/schemas/lens/builtin/furniture.rs",
        "mattress",
        "a type of furniture until furniture v1.2.0",
    ),
    (
        "crates/dpp-rules/src/batteries/critical_raw_material.rs",
        "aluminium",
        "a critical raw material in a battery",
    ),
    (
        "plugins/product-groups/product-group-construction/src/lib.rs",
        "steel",
        "a construction product made of it",
    ),
    (
        "plugins/product-groups/product-group-toy/src/lib.rs",
        "textile",
        "what a toy is made of",
    ),
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The words in `text`, an identifier taken apart at its capitals and underscores. A run of
/// capitals ends before the one that begins a word: `NotABattery` is `not a battery`.
fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    let mut previous = ' ';
    let mut spaced = String::with_capacity(text.len() + 16);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let begins_a_word =
            previous.is_uppercase() && chars.peek().is_some_and(|n| n.is_lowercase());
        if c.is_uppercase() && (previous.is_lowercase() || begins_a_word) {
            spaced.push(' ');
        }
        spaced.push(if c.is_alphanumeric() { c } else { ' ' });
        previous = c;
    }
    let words: Vec<String> = spaced.split_whitespace().map(str::to_lowercase).collect();
    words.into_iter()
}

/// The groups `text` names.
fn named(text: &str) -> BTreeSet<&'static str> {
    let words: BTreeSet<String> = words(text).collect();
    GROUPS
        .iter()
        .filter(|(_, names)| names.iter().any(|name| words.contains(*name)))
        .map(|(group, _)| *group)
        .collect()
}

/// The code of a source file: its lines without the comments.
fn code(src: &str) -> String {
    let lines = src
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .map(|line| line.split_once(" // ").map_or(line, |(code, _)| code));
    lines.collect::<Vec<_>>().join("\n")
}

/// `statement` without the attributes in front of it.
fn after_attributes(mut statement: &str) -> &str {
    loop {
        statement = statement.trim_start();
        let inside = statement
            .strip_prefix("#![")
            .or(statement.strip_prefix("#["));
        let Some(inside) = inside else {
            return statement;
        };
        let mut open = 1;
        let end = inside.find(|c| {
            open += i32::from(c == '[') - i32::from(c == ']');
            open == 0
        });
        statement = end.map_or("", |end| &inside[end + 1..]);
    }
}

/// What a file says of its own. A `mod.rs` or a `lib.rs` says what there is, and its `mod`
/// and `use` statements name a group as a table of contents does.
fn own_code(path: &str, src: &str) -> String {
    let code = code(src);
    if !path.ends_with("/mod.rs") && !path.ends_with("/lib.rs") {
        return code;
    }
    let statements = code.split(';').filter(|statement| {
        let mut words = after_attributes(statement).split_whitespace();
        let kind = words.find(|word| !word.starts_with("pub"));
        !matches!(kind, Some("mod" | "use"))
    });
    statements.collect::<Vec<_>>().join(";")
}

/// The group a file belongs to, by its path.
fn owner(path: &str) -> Option<&'static str> {
    if let Some((_, group)) = OWNED.iter().find(|(dir, _)| path.starts_with(dir)) {
        return Some(group);
    }
    let of_the_path = named(path);
    assert!(of_the_path.len() < 2, "{path} names two groups");
    of_the_path.into_iter().next()
}

/// Every source file of the crates and the plugins, relative to the workspace, that is not
/// a test.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name != "tests") {
                    walk(&path, root, out);
                }
            } else if path.extension().is_some_and(|e| e == "rs") {
                let relative = path.strip_prefix(root).expect("below the root");
                let relative = relative.display().to_string().replace('\\', "/");
                out.push((relative, fs::read_to_string(&path).expect("UTF-8")));
            }
        }
    }
    let root = workspace_root();
    let mut out = Vec::new();
    for packages in [
        "crates",
        "plugins",
        "plugins/product-groups",
        "plugins/examples",
    ] {
        for entry in fs::read_dir(root.join(packages)).expect("the packages") {
            let src = entry.expect("an entry").path().join("src");
            if src.is_dir() {
                walk(&src, &root, &mut out);
            }
        }
    }
    out.sort();
    assert!(out.len() > 300, "found {} source files", out.len());
    out
}

#[test]
fn a_product_group_is_named_in_its_own_files_and_where_groups_are_listed() {
    let mut faults = Vec::new();
    for (path, src) in sources() {
        if DISPATCH.iter().any(|(listed, _)| *listed == path) {
            continue;
        }
        let owner = owner(&path);
        for group in named(&own_code(&path, &src)) {
            let excused = OTHER_MEANING
                .iter()
                .any(|(listed, word, _)| *listed == path && *word == group);
            if Some(group) == owner || excused {
                continue;
            }
            faults.push(match owner {
                Some(owner) => format!("{path} belongs to `{owner}` and names `{group}`"),
                None => format!("{path} is shared and names `{group}`"),
            });
        }
    }
    assert!(
        faults.is_empty(),
        "{} place(s) where one product group is in the way of another. Put what is about \
         a group into that group's own file, behind a question every group answers. A file \
         that only lists the groups or hands over to one belongs in `DISPATCH`:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// An entry nothing needs any more would let the next mention through.
#[test]
fn every_exception_is_still_needed() {
    let sources = sources();
    let names = |path: &str| {
        let found = sources.iter().find(|(listed, _)| listed == path);
        let (path, src) = found.unwrap_or_else(|| panic!("{path} is gone"));
        named(&own_code(path, src))
    };
    for (path, what) in DISPATCH {
        assert!(!names(path).is_empty(), "{path} names no group: {what}");
        assert_eq!(owner(path), None, "{path} belongs to a group");
    }
    for (path, group, why) in OTHER_MEANING {
        assert!(names(path).contains(group), "{path}, `{group}`: {why}");
    }
    for (dir, group) in OWNED {
        let mut inside = sources.iter().filter(|(path, _)| path.starts_with(dir));
        assert!(
            inside.any(|(_, src)| named(&code(src)).contains(group)),
            "{dir} is not about `{group}`"
        );
    }
}

#[test]
fn a_group_is_seen_in_an_identifier_and_in_a_text() {
    for (text, expected) in [
        ("BatteryData", vec!["battery"]),
        ("NotABattery, EUToyAct", vec!["battery", "toy"]),
        ("dpp_rules::batteries::category", vec!["battery"]),
        ("the_toy_and_the_tyre", vec!["toy", "tyre"]),
        ("\"a textile passport\"", vec!["textile"]),
        ("electronic_address, stoyed, mattressy", vec![]),
    ] {
        assert_eq!(
            named(text).into_iter().collect::<Vec<_>>(),
            expected,
            "{text}"
        );
    }
    assert_eq!(
        code("let a = 1; // battery\n// steel\n/// toy"),
        "let a = 1;"
    );

    let index = "#![allow(dead_code)]\npub mod battery;\npub(crate) use toy::{A, B};\n\
                 #[cfg(feature = \"bundle\")]\n#[rustfmt::skip]\nmod tyre;\n\
                 #[doc = \"[a]\"]\npub const KEY: &str = \"steel\";";
    let own = own_code("a/mod.rs", index);
    assert_eq!(named(&own).into_iter().collect::<Vec<_>>(), ["steel"]);
}
