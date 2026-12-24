//! The vendored AAS metamodel schemas are the bytes their notice records.
//!
//! Every "schema-valid against IDTA-01001" test here is only as strict as these files, and
//! a copy with a `required` list missing would still pass them all.

use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

#[test]
fn the_vendored_files_are_the_bytes_recorded_here() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/aas");
    let notice = fs::read_to_string(dir.join("NOTICE.md")).expect("NOTICE.md");
    // One column for each file, and the row says what of it.
    let row = |label: &str| -> Vec<String> {
        let line = notice
            .lines()
            .find(|line| line.starts_with(&format!("| {label}")))
            .unwrap_or_else(|| panic!("NOTICE.md has no row {label:?}"));
        let cells = line.trim_matches('|').split('|').skip(1);
        cells
            .map(|cell| cell.trim().trim_matches('`').to_owned())
            .collect()
    };
    let (files, sizes, hashes) = (row("|"), row("**Size (bytes)**"), row("**SHA-256**"));

    let mut vendored: Vec<String> = fs::read_dir(&dir)
        .expect("the directory")
        .map(|entry| entry.expect("an entry").file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".json"))
        .collect();
    vendored.sort();
    assert_eq!(files, vendored, "the notice names every vendored file");
    // `zip` stops at the shortest, so a cell left out would leave a file unchecked.
    assert_eq!(sizes.len(), files.len(), "a size for every file");
    assert_eq!(hashes.len(), files.len(), "a hash for every file");

    for ((file, size), hash) in files.iter().zip(sizes).zip(hashes) {
        let bytes = fs::read(dir.join(file)).unwrap();
        assert_eq!(bytes.len().to_string(), size.replace(' ', ""), "{file}");
        assert_eq!(hex::encode(Sha256::digest(&bytes)), hash, "{file}");
    }
}
