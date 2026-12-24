//! Finds every integer a schema declares, and puts a value there to see who refuses it.

use std::collections::BTreeSet;

use semver::Version;
use serde_json::Value;

use crate::product_group::ProductGroupData;
use crate::schemas::VersionedSchemaRegistry;

use super::super::comparison::{current_schema, current_version, group_key};
use super::super::samples::fully_populated_samples;
use super::super::shipped::{PathPart, resolve};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct IntegerPath {
    pub(super) parts: Vec<PathPart>,
    pub(super) minimum: Option<String>,
    pub(super) maximum: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum BoundaryDirection {
    SchemaAcceptsTypedReadRejects,
    TypedReadAcceptsSchemaRejects,
}

pub(super) struct KnownBoundaryMismatch {
    pub(super) group: &'static str,
    pub(super) path: &'static str,
    pub(super) direction: BoundaryDirection,
    pub(super) reason: &'static str,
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

pub(super) fn collect_integer_paths(
    root: &Value,
    node: &Value,
    parts: &mut Vec<PathPart>,
    paths: &mut BTreeSet<IntegerPath>,
) {
    let node = resolve(root, node);
    // A language map is an object from a language tag to a text. Its `additionalProperties`
    // describes the texts, not members to walk, and a text is a string, so it holds no integer
    // path. Anything else under the mark would be a construct this walker does not follow.
    if node.get("x-multilingual") == Some(&Value::Bool(true)) {
        let texts = node
            .get("additionalProperties")
            .map(|texts| resolve(root, texts));
        assert!(
            texts.and_then(|texts| texts.get("type")) == Some(&Value::from("string"))
                && node.get("properties").is_none()
                && node.get("items").is_none(),
            "{} is marked x-multilingual but is not a map of strings",
            path_string(parts)
        );
        return;
    }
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

pub(super) fn path_string(parts: &[PathPart]) -> String {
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

pub(super) fn display_path(parts: &[PathPart]) -> String {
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

pub(super) fn bounded_probe(path: &IntegerPath) -> u64 {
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

pub(super) fn verdicts(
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

pub(super) fn current_integer_paths() -> Vec<(String, Version, Value, BTreeSet<IntegerPath>)> {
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
