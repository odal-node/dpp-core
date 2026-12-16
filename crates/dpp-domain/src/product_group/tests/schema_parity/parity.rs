//! The test that every typed product group agrees with its current schema, and the list
//! of disagreements that exist today and have not been decided.

use std::collections::{BTreeMap, BTreeSet};

use crate::schemas::VersionedSchemaRegistry;

use super::comparison::{
    Direction, assert_alternatives_covered, current_schema, current_version, empty_arrays,
    group_key, mismatches, payload_of,
};
use super::samples::fully_populated_samples;

/// A real disagreement between a type and its schema that has not been decided yet.
#[derive(Clone, Copy)]
struct KnownMismatch {
    group: &'static str,
    direction: Direction,
    path: &'static str,
    reason: &'static str,
}

/// The disagreements that exist today, each with the reason it is not yet fixed. The
/// test fails on an entry that no longer disagrees, so this list cannot go stale.
const KNOWN_MISMATCHES: &[KnownMismatch] = &[];

/// What is wrong with the mismatches found, against the known list: a disagreement
/// not listed, and a listed one that is no longer found.
fn reconciliation_problems(
    found: &BTreeMap<(String, Direction, String), String>,
    known: &[KnownMismatch],
) -> Vec<String> {
    let mut listed = BTreeSet::new();
    let mut problems = Vec::new();
    for entry in known {
        if entry.reason.is_empty() {
            problems.push(format!(
                "{} at {}: the entry has no reason",
                entry.group, entry.path
            ));
        }
        if !listed.insert((
            entry.group.to_owned(),
            entry.direction,
            entry.path.to_owned(),
        )) {
            problems.push(format!("{} at {}: listed twice", entry.group, entry.path));
        }
    }
    for ((group, direction, path), detail) in found {
        if !listed.contains(&(group.clone(), *direction, path.clone())) {
            problems.push(format!(
                "{group}: {direction:?} at {path} {detail} is not in KNOWN_MISMATCHES"
            ));
        }
    }
    for (group, direction, path) in &listed {
        if !found.contains_key(&(group.clone(), *direction, path.clone())) {
            problems.push(format!(
                "{group}: {direction:?} at {path} is listed in KNOWN_MISMATCHES but no longer \
                 disagrees; remove the entry"
            ));
        }
    }
    problems
}

#[test]
fn every_typed_product_group_matches_its_current_schema_in_both_directions() {
    let samples = fully_populated_samples();
    let sampled: BTreeSet<String> = samples.iter().map(group_key).collect();
    let registry = VersionedSchemaRegistry::new();
    let schemed: BTreeSet<String> = registry
        .product_groups()
        .into_iter()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        sampled, schemed,
        "every product group with an embedded schema needs a fully populated sample here, \
         and every sample needs one"
    );

    let mut found = BTreeMap::new();
    for sample in &samples {
        let group = group_key(sample);
        let version = current_version(&group);
        let schema = current_schema(&group);
        assert_alternatives_covered(&schema, &group);
        let payload = payload_of(sample);
        // A comparison of a sample the schema rejects says little about a passport.
        registry
            .validate_strict(&group, &version, &payload)
            .unwrap_or_else(|e| {
                panic!("{group} v{version}: the fully populated sample fails its schema: {e:?}")
            });
        let mut empty = Vec::new();
        empty_arrays(&payload, "$", &mut empty);
        assert!(
            empty.is_empty(),
            "{group}: the sample leaves these arrays empty, so their items are never compared: \
             {empty:?}"
        );
        for mismatch in mismatches(&schema, &group, &payload) {
            found
                .entry((group.clone(), mismatch.direction, mismatch.path))
                .or_insert(mismatch.detail);
        }
    }

    let problems = reconciliation_problems(&found, KNOWN_MISMATCHES);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_known_list_fails_on_a_missing_entry_and_on_a_stale_one() {
    let entry = KnownMismatch {
        group: "battery",
        direction: Direction::DeclaredButNotEmitted,
        path: "$.x",
        reason: "planted",
    };
    let mut both = BTreeMap::new();
    both.insert(
        (
            "battery".to_owned(),
            Direction::DeclaredButNotEmitted,
            "$.x".to_owned(),
        ),
        String::new(),
    );

    assert!(reconciliation_problems(&both, &[entry]).is_empty());
    // Listed but no longer found: stale.
    assert_eq!(reconciliation_problems(&BTreeMap::new(), &[entry]).len(), 1);
    // Found but not listed: an undecided disagreement.
    assert_eq!(reconciliation_problems(&both, &[]).len(), 1);
}
