//! Every shipped schema version's integer paths, judged by the version's schema and by a stored
//! read through `Passport::from_stored`.

use std::collections::BTreeSet;

use semver::Version;
use serde_json::Value;

use crate::schemas::VersionedSchemaRegistry;

use super::super::shipped::{
    NOT_TYPED_READABLE, frozen_document, schema_of, shipped_versions, stored_read_accepts,
    with_leaf,
};
use super::known_boundaries::{INTEGER_UNFIXTURABLE, covers, known_entries, table_shape_problems};
use super::walker::{BoundaryDirection, bounded_probe, collect_integer_paths, display_path};

/// Record a disagreement between the schema and the stored read at one probe, if there is one.
fn record_disagreement(
    found: &mut BTreeSet<(String, Version, BoundaryDirection, String)>,
    group: &str,
    version: &Version,
    path: &str,
    schema_accepts: bool,
    typed_accepts: bool,
) {
    let direction = match (schema_accepts, typed_accepts) {
        (true, false) => BoundaryDirection::SchemaAcceptsTypedReadRejects,
        (false, true) => BoundaryDirection::TypedReadAcceptsSchemaRejects,
        _ => return,
    };
    found.insert((
        group.to_owned(),
        version.clone(),
        direction,
        path.to_owned(),
    ));
}

/// Every shipped `(group, version)` and every integer path that version declares.
///
/// Each path is first written into the version's frozen document, and that base must validate
/// against the schema. A base the schema refuses is not fixturable: it is listed in
/// `INTEGER_UNFIXTURABLE` and not probed. A version no stored read can return is listed in
/// `NOT_TYPED_READABLE`: its base is still checked against the schema, but it is not probed, since
/// no probe can pass its stored read. Both tables are asserted exactly, so a silent skip cannot
/// pass.
///
/// The typed side is `Passport::from_stored`: accepted means `Ok`, and an older version reaches the
/// current types through its lens.
#[test]
fn every_shipped_version_reads_integers_like_its_schema() {
    let registry = VersionedSchemaRegistry::new();
    let mut found: BTreeSet<(String, Version, BoundaryDirection, String)> = BTreeSet::new();
    let mut unfixturable: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut untyped: BTreeSet<(String, String)> = BTreeSet::new();
    let (mut versions_probed, mut paths_probed) = (0usize, 0usize);

    for (group, version) in shipped_versions(&registry) {
        let version_text = version.to_string();
        let schema = schema_of(&registry, &group, &version);
        let frozen = frozen_document(&group, &version);
        let typed = stored_read_accepts(&group, &version_text, frozen.clone());
        if typed {
            versions_probed += 1;
        } else {
            untyped.insert((group.clone(), version_text.clone()));
        }

        let mut paths = BTreeSet::new();
        collect_integer_paths(&schema, &schema, &mut Vec::new(), &mut paths);
        for path in paths {
            let name = display_path(&path.parts);
            let probe = bounded_probe(&path);
            let base = with_leaf(&schema, &frozen, &path.parts, Value::from(probe));
            if registry.validate(&group, &version, &base).is_err() {
                unfixturable.insert((group.clone(), version_text.clone(), name));
                continue;
            }
            if !typed {
                continue;
            }
            paths_probed += 1;

            // Schema verdict and stored-read verdict for one leaf value at this path.
            let judge = |leaf: Value| -> (bool, bool) {
                let doc = with_leaf(&schema, &frozen, &path.parts, leaf);
                let schema_accepts = registry.validate(&group, &version, &doc).is_ok();
                (
                    schema_accepts,
                    stored_read_accepts(&group, &version_text, doc),
                )
            };

            // Integral notation is accepted by both, a fraction refused by both.
            for (spelling, expected) in [
                (probe.to_string(), true),
                (format!("{probe}.0"), true),
                (format!("{probe}e0"), true),
                (format!("{probe}.5"), false),
            ] {
                let number: Value =
                    serde_json::from_str(&spelling).expect("valid integral or fractional number");
                let (schema_accepts, typed_accepts) = judge(number);
                assert_eq!(
                    schema_accepts, expected,
                    "{group} v{version_text} {name} with {spelling}: schema result"
                );
                assert_eq!(
                    typed_accepts, expected,
                    "{group} v{version_text} {name} with {spelling}: stored-read result"
                );
            }

            // A negative value: refused by both where the schema has a minimum of zero or more.
            let (schema_accepts, typed_accepts) = judge(Value::from(-1));
            record_disagreement(
                &mut found,
                &group,
                &version,
                &name,
                schema_accepts,
                typed_accepts,
            );

            match path.maximum.as_deref().map(|bound| {
                bound
                    .parse::<f64>()
                    .expect("numeric schema maximum")
                    .floor()
            }) {
                Some(maximum) => {
                    let maximum = maximum as u64;
                    assert_eq!(
                        judge(Value::from(maximum)),
                        (true, true),
                        "{group} v{version_text} {name} must accept its maximum {maximum}"
                    );
                    let (schema_accepts, typed_accepts) = judge(Value::from(maximum + 1));
                    assert!(
                        !schema_accepts,
                        "{group} v{version_text} {name} accepts maximum + 1"
                    );
                    record_disagreement(
                        &mut found,
                        &group,
                        &version,
                        &name,
                        schema_accepts,
                        typed_accepts,
                    );
                }
                None => {
                    // No maximum: the typed width is the only bound, so probe past u32.
                    let (schema_accepts, typed_accepts) = judge(Value::from(4_294_967_296_u64));
                    assert!(
                        schema_accepts,
                        "{group} v{version_text} {name} has no maximum but rejects 4294967296"
                    );
                    record_disagreement(
                        &mut found,
                        &group,
                        &version,
                        &name,
                        schema_accepts,
                        typed_accepts,
                    );
                }
            }
        }
    }

    let known = known_entries();
    let mut problems = table_shape_problems();
    for (group, version, direction, path) in &found {
        if !covers(&known, group, version, *direction, path) {
            problems.push(format!(
                "{group} v{version}: {direction:?} at {path}: not listed"
            ));
        }
    }
    for entry in &known {
        let fired = found.iter().any(|(group, version, direction, path)| {
            entry.group == group.as_str()
                && entry.path == path.as_str()
                && entry.direction == *direction
                && entry.versions.matches(version)
        });
        if !fired {
            problems.push(format!(
                "{}: {:?} at {} is listed but no shipped version it names disagrees",
                entry.group, entry.direction, entry.path
            ));
        }
    }

    let listed_unfixturable: BTreeSet<(String, String, String)> = INTEGER_UNFIXTURABLE
        .iter()
        .map(|(group, version, path, reason)| {
            assert!(
                !reason.is_empty(),
                "{group} v{version} {path} has no reason"
            );
            (
                (*group).to_owned(),
                (*version).to_owned(),
                (*path).to_owned(),
            )
        })
        .collect();
    for entry in unfixturable.difference(&listed_unfixturable) {
        problems.push(format!("not fixturable and not listed: {entry:?}"));
    }
    for entry in listed_unfixturable.difference(&unfixturable) {
        problems.push(format!(
            "listed as not fixturable but its base validates: {entry:?}"
        ));
    }

    let listed_untyped: BTreeSet<(String, String)> = NOT_TYPED_READABLE
        .iter()
        .map(|(group, version, reason)| {
            assert!(!reason.is_empty(), "{group} v{version} has no reason");
            ((*group).to_owned(), (*version).to_owned())
        })
        .collect();
    for entry in untyped.difference(&listed_untyped) {
        problems.push(format!(
            "no stored read, not listed as untypeable: {entry:?}"
        ));
    }
    for entry in listed_untyped.difference(&untyped) {
        problems.push(format!(
            "listed as untypeable but its stored read succeeds: {entry:?}"
        ));
    }

    println!(
        "{versions_probed} typed-readable shipped versions, {paths_probed} integer paths probed, \
         {} not fixturable, {} not typed-readable",
        unfixturable.len(),
        untyped.len()
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
