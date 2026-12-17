//! Draft-07 integer notation and typed-read boundary parity for current schemas.

use std::collections::{BTreeMap, BTreeSet};

use semver::Version;
use serde_json::Value;

use crate::product_group::ProductGroupData;
use crate::schemas::VersionedSchemaRegistry;

use super::comparison::{current_schema, current_version, group_key};
use super::samples::fully_populated_samples;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum PathPart {
    Property(String),
    Item(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct IntegerPath {
    parts: Vec<PathPart>,
    minimum: Option<String>,
    maximum: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum BoundaryDirection {
    SchemaAcceptsTypedReadRejects,
    TypedReadAcceptsSchemaRejects,
}

struct KnownBoundaryMismatch {
    group: &'static str,
    path: &'static str,
    direction: BoundaryDirection,
    reason: &'static str,
}

mod known_boundaries;
use known_boundaries::KNOWN_BOUNDARY_MISMATCHES;

fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let mut node = node;
    for _ in 0..16 {
        let Some(reference) = node.get("$ref") else {
            return node;
        };
        let target = reference
            .as_str()
            .and_then(|reference| reference.strip_prefix('#'))
            .unwrap_or_else(|| panic!("integer-path walker found a non-local $ref: {reference}"));
        node = root
            .pointer(target)
            .unwrap_or_else(|| panic!("integer-path walker could not resolve $ref {reference}"));
    }
    panic!("integer-path walker found a $ref chain longer than 16 hops")
}

fn has_integer_type(node: &Value) -> bool {
    match node.get("type") {
        Some(Value::String(kind)) => kind == "integer",
        Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind.as_str() == Some("integer")),
        _ => false,
    }
}

/// Fail on a keyword that can hold a value's subschema and that the walker does not follow.
///
/// An integer declared under one of these would otherwise never be driven, and the test would
/// pass without having looked at it. Reported, never skipped, as in the type and schema parity.
fn refuse_unwalked_keywords(node: &Value, parts: &[PathPart]) {
    const UNWALKED: [&str; 8] = [
        "patternProperties",
        "if",
        "then",
        "else",
        "not",
        "contains",
        "dependencies",
        "additionalItems",
    ];
    let found = UNWALKED
        .iter()
        .find(|keyword| node.get(**keyword).is_some())
        .copied()
        .or_else(|| {
            node.get("additionalProperties")
                .filter(|value| value.is_object())
                .map(|_| "additionalProperties")
        });
    if let Some(keyword) = found {
        panic!(
            "integer-path walker does not follow `{keyword}` at {}; teach it before relying on it",
            path_string(parts)
        );
    }
}

fn collect_integer_paths(
    root: &Value,
    node: &Value,
    parts: &mut Vec<PathPart>,
    paths: &mut BTreeSet<IntegerPath>,
) {
    let node = resolve(root, node);
    refuse_unwalked_keywords(node, parts);
    if has_integer_type(node) {
        paths.insert(IntegerPath {
            parts: parts.clone(),
            minimum: node.get("minimum").map(Value::to_string),
            maximum: node.get("maximum").map(Value::to_string),
        });
    }

    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        for (name, child) in properties {
            parts.push(PathPart::Property(name.clone()));
            collect_integer_paths(root, child, parts, paths);
            parts.pop();
        }
    }

    if let Some(items) = node.get("items") {
        match items {
            Value::Array(tuple) => {
                for (index, child) in tuple.iter().enumerate() {
                    parts.push(PathPart::Item(index));
                    collect_integer_paths(root, child, parts, paths);
                    parts.pop();
                }
            }
            Value::Object(_) => {
                parts.push(PathPart::Item(0));
                collect_integer_paths(root, items, parts, paths);
                parts.pop();
            }
            _ => {}
        }
    }

    for keyword in ["oneOf", "anyOf", "allOf"] {
        if let Some(alternatives) = node.get(keyword).and_then(Value::as_array) {
            for alternative in alternatives {
                collect_integer_paths(root, alternative, parts, paths);
            }
        }
    }
}

fn path_string(parts: &[PathPart]) -> String {
    let mut path = String::from("$");
    for part in parts {
        match part {
            PathPart::Property(property) => {
                path.push('.');
                path.push_str(property);
            }
            PathPart::Item(index) => path.push_str(&format!("[{index}]")),
        }
    }
    path
}

fn display_path(parts: &[PathPart]) -> String {
    path_string(parts)
        .strip_prefix("$.")
        .unwrap_or_else(|| panic!("integer path has no property: {}", path_string(parts)))
        .to_owned()
}

fn set_at_path(value: &mut Value, parts: &[PathPart], replacement: Value) {
    let Some((part, rest)) = parts.split_first() else {
        *value = replacement;
        return;
    };
    let child = match (part, value) {
        (PathPart::Property(property), Value::Object(object)) => object
            .get_mut(property)
            .unwrap_or_else(|| panic!("sample is missing schema property {property}")),
        (PathPart::Item(index), Value::Array(items)) => items
            .get_mut(*index)
            .unwrap_or_else(|| panic!("sample is missing array item {index}")),
        (PathPart::Property(property), other) => {
            panic!("sample path expects object at {property}, got {other}")
        }
        (PathPart::Item(index), other) => {
            panic!("sample path expects array at item {index}, got {other}")
        }
    };
    set_at_path(child, rest, replacement);
}

fn bounded_probe(path: &IntegerPath) -> u64 {
    let minimum = path
        .minimum
        .as_deref()
        .map(|bound| bound.parse::<f64>().expect("numeric schema minimum").ceil())
        .unwrap_or(0.0);
    let maximum = path
        .maximum
        .as_deref()
        .map(|bound| {
            bound
                .parse::<f64>()
                .expect("numeric schema maximum")
                .floor()
        })
        .unwrap_or(f64::INFINITY);
    // 7 where the bounds allow it, else the minimum: the probe then sits at the bottom of the
    // range, so `probe.5` is refused for its fraction alone and not also for passing a maximum.
    let probe = if (minimum..=maximum).contains(&7.0) {
        7.0
    } else {
        minimum
    };
    assert!(
        probe + 0.5 <= maximum,
        "{} leaves no room above its probe for a fractional case within its bounds",
        path_string(&path.parts)
    );
    assert!(
        probe.is_finite()
            && probe >= 0.0
            && probe.fract() == 0.0
            && probe <= 9_007_199_254_740_991.0,
        "{} has no non-negative, exactly representable integral probe within its schema bounds",
        path_string(&path.parts)
    );
    probe as u64
}

fn verdicts(
    registry: &VersionedSchemaRegistry,
    group: &str,
    version: &Version,
    sample: &Value,
    path: &IntegerPath,
    replacement: Value,
) -> (bool, bool) {
    let mut full = sample.clone();
    set_at_path(&mut full, &path.parts, replacement);
    let mut payload = full.clone();
    payload
        .as_object_mut()
        .expect("product-group sample serialises as an object")
        .remove("productGroup");
    (
        registry.validate(group, version, &payload).is_ok(),
        serde_json::from_value::<ProductGroupData>(full).is_ok(),
    )
}

fn current_integer_paths() -> Vec<(String, Version, Value, BTreeSet<IntegerPath>)> {
    let mut found = Vec::new();
    for sample in fully_populated_samples() {
        let group = group_key(&sample);
        let version: Version = current_version(&group)
            .parse()
            .expect("the current schema version is semver");
        let schema = current_schema(&group);
        let mut paths = BTreeSet::new();
        collect_integer_paths(&schema, &schema, &mut Vec::new(), &mut paths);
        if paths.is_empty() {
            continue;
        }
        let sample = serde_json::to_value(sample).expect("typed sample serialises");
        found.push((group, version, sample, paths));
    }
    found
}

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

    let mut listed = BTreeSet::new();
    let mut problems = Vec::new();
    for known in KNOWN_BOUNDARY_MISMATCHES {
        if known.reason.is_empty() {
            problems.push(format!("{} at {} has no reason", known.group, known.path));
        }
        if !listed.insert((
            known.group.to_owned(),
            known.direction,
            known.path.to_owned(),
        )) {
            problems.push(format!("{} at {} is listed twice", known.group, known.path));
        }
    }
    for ((group, direction, path), detail) in &found {
        if !listed.contains(&(group.clone(), *direction, path.clone())) {
            problems.push(format!(
                "{group}: {direction:?} at {path}: {detail} is not listed"
            ));
        }
    }
    for (group, direction, path) in listed {
        if !found.contains_key(&(group.clone(), direction, path.clone())) {
            problems.push(format!(
                "{group}: {direction:?} at {path} is listed but no longer disagrees"
            ));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
