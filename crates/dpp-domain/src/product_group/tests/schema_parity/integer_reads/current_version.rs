//! The current schemas' integer paths, judged by the schema and by the typed read.

use std::collections::BTreeMap;

use semver::Version;
use serde_json::Value;

use crate::schemas::VersionedSchemaRegistry;

use super::super::comparison::current_version;
use super::known_boundaries::{covers, known_entries, table_shape_problems};
use super::walker::{
    BoundaryDirection, bounded_probe, current_integer_paths, display_path, path_string, verdicts,
};

#[test]
fn current_integer_paths_accept_integral_notation_and_reject_fractions() {
    let registry = VersionedSchemaRegistry::new();
    let groups = current_integer_paths();
    assert!(groups.iter().any(|(group, _, _, _)| group == "battery"));
    assert!(groups.iter().any(|(group, _, _, _)| group == "electronics"));
    assert!(groups.iter().any(|(group, _, _, _)| group == "textile"));

    for (group, version, sample, paths) in groups {
        println!("{group}: {} integer schema paths", paths.len());
        for path in paths {
            let integer = bounded_probe(&path);
            let cases = [
                (integer.to_string(), true),
                (format!("{integer}.0"), true),
                (format!("{integer}e0"), true),
                (format!("{integer}.5"), false),
            ];
            for (spelling, expected) in cases {
                let number: Value =
                    serde_json::from_str(&spelling).expect("valid integral or fractional number");
                let (schema_accepts, typed_read_accepts) =
                    verdicts(&registry, &group, &version, &sample, &path, number);
                let path_name = path_string(&path.parts);
                assert_eq!(
                    schema_accepts, expected,
                    "{group} v{version} {path_name} with {spelling}: schema result"
                );
                assert_eq!(
                    typed_read_accepts, expected,
                    "{group} v{version} {path_name} with {spelling}: typed-read result"
                );
            }
        }
    }
}

#[test]
fn integer_width_and_schema_maximum_differences_are_reconciled() {
    let registry = VersionedSchemaRegistry::new();
    let mut found = BTreeMap::new();

    for (group, version, sample, paths) in current_integer_paths() {
        for path in paths {
            let path_name = display_path(&path.parts);
            if let Some(maximum) = &path.maximum {
                let maximum = maximum
                    .parse::<f64>()
                    .expect("numeric schema maximum")
                    .floor();
                assert!(
                    maximum >= 0.0 && maximum <= u64::MAX as f64,
                    "{group} {path_name} has an unsupported maximum {maximum}"
                );
                let maximum = maximum as u64;
                let maximum_result = verdicts(
                    &registry,
                    &group,
                    &version,
                    &sample,
                    &path,
                    Value::from(maximum),
                );
                assert_eq!(
                    maximum_result,
                    (true, true),
                    "{group} v{version} {path_name} must accept its declared maximum"
                );

                let above_maximum = maximum.checked_add(1).expect("maximum + 1 fits u64");
                let above_result = verdicts(
                    &registry,
                    &group,
                    &version,
                    &sample,
                    &path,
                    Value::from(above_maximum),
                );
                assert!(
                    !above_result.0,
                    "{group} v{version} {path_name} accepted maximum + 1"
                );
                if above_result.1 {
                    found.insert(
                        (
                            group.clone(),
                            BoundaryDirection::TypedReadAcceptsSchemaRejects,
                            path_name,
                        ),
                        format!("typed read accepts maximum + 1 ({above_maximum})"),
                    );
                }
            } else {
                let beyond_u32 = Value::from(4_294_967_296_u64);
                let (schema_accepts, typed_read_accepts) =
                    verdicts(&registry, &group, &version, &sample, &path, beyond_u32);
                assert!(
                    schema_accepts,
                    "{group} v{version} {path_name} has no maximum but rejects 4294967296"
                );
                if !typed_read_accepts {
                    found.insert(
                        (
                            group.clone(),
                            BoundaryDirection::SchemaAcceptsTypedReadRejects,
                            path_name,
                        ),
                        "schema accepts 4294967296 but the typed integer width refuses it"
                            .to_owned(),
                    );
                }
            }
        }
    }

    let known = known_entries();
    let mut problems = table_shape_problems();
    for ((group, direction, path), detail) in &found {
        let version: Version = current_version(group)
            .parse()
            .expect("the current schema version is semver");
        if !covers(&known, group, &version, *direction, path) {
            problems.push(format!(
                "{group}: {direction:?} at {path}: {detail} is not listed"
            ));
        }
    }
    // An entry need not disagree in the current version: an older version can be the only one
    // where a path has no maximum. The stale check is judged over every shipped version in
    // `every_shipped_version_reads_integers_like_its_schema`.
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
