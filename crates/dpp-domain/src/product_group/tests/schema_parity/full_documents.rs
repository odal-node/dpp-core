//! The samples as files, for a program that cannot use the types: a compiled plugin.
//!
//! The frozen documents of `tests/fixtures/schema-compat` state little more than the
//! required fields. A plugin that misreads an optional one passes on all of them, as
//! the electronics plugin did when it took `repairabilityScore` for a number. These
//! documents state every field, and a field added to a type has to be added to its
//! sample, so they stay complete.
//!
//! Regenerate them with
//! `UPDATE_FULL_DOCUMENTS=1 cargo test -p dpp-domain full_documents`, and read the diff.

use std::fs;
use std::path::Path;

use serde_json::Value;

use super::samples::fully_populated_samples;
use crate::validation::validate_product_group_data;

/// The JSON pointer of each number of `value` that is written as a decimal.
fn decimals(value: &Value, at: &str, out: &mut Vec<String>) {
    match value {
        Value::Number(number) if number.is_f64() => out.push(at.to_owned()),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                decimals(item, &format!("{at}/{index}"), out);
            }
        }
        Value::Object(members) => {
            for (name, member) in members {
                decimals(member, &format!("{at}/{name}"), out);
            }
        }
        _ => {}
    }
}

/// So one that is not finite is refused wherever it stands, and named as JSON names it.
#[test]
fn validation_looks_at_every_decimal_of_every_product_group() {
    for sample in fully_populated_samples() {
        let group = sample.product_group();
        let mut stated = Vec::new();
        decimals(
            &serde_json::to_value(&sample).expect("a sample serialises"),
            "",
            &mut stated,
        );
        let mut seen = sample.numbers(&|_| true);
        stated.sort();
        seen.sort();
        assert!(!stated.is_empty(), "{group:?} states no decimal");
        assert_eq!(seen, stated, "{group:?}");
    }
}

#[test]
fn the_full_documents_are_the_samples_and_are_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/full-documents");
    let updating = std::env::var("UPDATE_FULL_DOCUMENTS").is_ok_and(|value| value == "1");
    let mut names = Vec::new();
    for sample in fully_populated_samples() {
        let group = sample.product_group().catalog_key().to_owned();
        if let Err(errors) = validate_product_group_data(&sample) {
            panic!("the {group} sample is not valid: {errors:?}");
        }
        let mut text = serde_json::to_string_pretty(&sample).expect("a sample serialises");
        text.push('\n');
        let name = format!("{group}.json");
        if updating {
            fs::write(dir.join(&name), &text).expect("writing a full document");
        }
        let committed = fs::read_to_string(dir.join(&name))
            .unwrap_or_else(|e| panic!("reading {name} in {}: {e}", dir.display()));
        assert_eq!(
            committed, text,
            "{name} is not the sample of today; see the module text for how to renew it"
        );
        names.push(name);
    }
    // A document of a product group that is gone would still be read by the plugins' tests.
    let mut files: Vec<String> = fs::read_dir(&dir)
        .expect("reading the full documents")
        .map(|entry| entry.expect("reading an entry").file_name())
        .map(|name| name.into_string().expect("a readable file name"))
        .collect();
    files.sort();
    names.sort();
    assert_eq!(files, names);
}
