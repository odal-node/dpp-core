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

use super::samples::fully_populated_samples;
use crate::validation::validate_product_group_data;

#[test]
fn the_full_documents_are_the_samples_and_are_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/full-documents");
    let updating = std::env::var_os("UPDATE_FULL_DOCUMENTS").is_some();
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
