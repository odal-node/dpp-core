//! The comparison itself: a serialised payload walked against a product group schema,
//! reporting each place the two disagree, with its path.

use semver::Version;
use serde_json::{Map, Value};

use crate::catalog::ProductGroupCatalog;
use crate::identifier::ProductIdentifier;
use crate::product_group::*;
use crate::schemas::VersionedSchemaRegistry;

use super::samples::gs1_identifier;

/// How a type and its schema disagree at one position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::product_group::tests) enum Direction {
    /// The type emits a key the schema does not declare there.
    EmittedButUndeclared,
    /// The schema declares a property the type does not emit there.
    DeclaredButNotEmitted,
    /// No `oneOf` or `anyOf` alternative selects the value there.
    NoAlternative,
    /// The schema uses a keyword this comparison does not model.
    Unmodelled,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::product_group::tests) struct Mismatch {
    pub(super) direction: Direction,
    /// `$` is the payload, `.key` a property and `[i]` an array item.
    pub(super) path: String,
    /// What was seen, for a reader of a failure. Empty where the path says it all.
    pub(super) detail: String,
}

impl Mismatch {
    pub(super) fn new(direction: Direction, path: &str, detail: &str) -> Self {
        Self {
            direction,
            path: path.to_owned(),
            detail: detail.to_owned(),
        }
    }
}

/// `$ref` chains are followed. Every reference in a product group schema is local.
const MAX_REF_HOPS: usize = 16;

/// Keywords that can declare properties, and that this comparison does not model.
const UNMODELLED_KEYWORDS: &[&str] = &[
    "allOf",
    "if",
    "then",
    "else",
    "patternProperties",
    "dependencies",
    "dependentSchemas",
    "unevaluatedProperties",
];

fn resolve<'a>(root: &'a Value, node: &'a Value) -> Result<&'a Value, String> {
    let mut node = node;
    for _ in 0..MAX_REF_HOPS {
        let Some(reference) = node.get("$ref") else {
            return Ok(node);
        };
        let target = reference
            .as_str()
            .and_then(|r| r.strip_prefix('#'))
            .ok_or_else(|| format!("non-local $ref {reference}"))?;
        node = root
            .pointer(target)
            .ok_or_else(|| format!("unresolved $ref {reference}"))?;
    }
    Err("$ref chain longer than the limit".to_owned())
}

/// Whether an alternative describes this object: every `const` it declares for a key
/// the object carries agrees with the object. These schemas discriminate their
/// alternatives that way.
fn selects(alternative: &Value, map: &Map<String, Value>) -> bool {
    alternative
        .get("properties")
        .and_then(Value::as_object)
        .is_none_or(|properties| {
            properties
                .iter()
                .all(|(name, sub)| match (sub.get("const"), map.get(name)) {
                    (Some(expected), Some(actual)) => expected == actual,
                    _ => true,
                })
        })
}

/// Reports each keyword of a schema node that can declare properties and that this
/// comparison does not model.
fn report_unmodelled(node: &Value, path: &str, out: &mut Vec<Mismatch>) {
    for keyword in UNMODELLED_KEYWORDS {
        if node.get(*keyword).is_some() {
            out.push(Mismatch::new(Direction::Unmodelled, path, keyword));
        }
    }
    if node
        .get("additionalProperties")
        .is_some_and(Value::is_object)
    {
        out.push(Mismatch::new(
            Direction::Unmodelled,
            path,
            "additionalProperties (schema form)",
        ));
    }
}

/// Compares one value with the schema node it must satisfy, and everything beneath it.
pub(super) fn compare(
    root: &Value,
    schema: &Value,
    value: &Value,
    path: &str,
    out: &mut Vec<Mismatch>,
) {
    let node = match resolve(root, schema) {
        Ok(node) => node,
        Err(detail) => {
            out.push(Mismatch::new(Direction::Unmodelled, path, &detail));
            return;
        }
    };
    // A language map is a leaf: the keys of its object are language tags chosen by the
    // document, which the schema declares by `propertyNames` and `additionalProperties`
    // and not by `properties`, so there is no declared member to compare. The value must
    // still be an object.
    if node.get("x-multilingual") == Some(&Value::Bool(true)) {
        if !value.is_object() {
            out.push(Mismatch::new(
                Direction::Unmodelled,
                path,
                "x-multilingual on a value that is not an object",
            ));
        }
        return;
    }
    report_unmodelled(node, path, out);
    match value {
        Value::Object(map) => compare_object(root, node, map, path, out),
        Value::Array(items) => match node.get("items") {
            None => {}
            Some(items_schema) if items_schema.is_object() => {
                for (index, item) in items.iter().enumerate() {
                    compare(root, items_schema, item, &format!("{path}[{index}]"), out);
                }
            }
            Some(_) => out.push(Mismatch::new(
                Direction::Unmodelled,
                path,
                "items (tuple or boolean form)",
            )),
        },
        _ => {}
    }
}

fn compare_object<'a>(
    root: &'a Value,
    node: &'a Value,
    map: &Map<String, Value>,
    path: &str,
    out: &mut Vec<Mismatch>,
) {
    let mut declared: Vec<(&'a str, &'a Value)> = Vec::new();
    collect_declared(root, node, map, path, &mut declared, out);
    for key in map.keys() {
        if !declared.iter().any(|(name, _)| *name == key.as_str()) {
            out.push(Mismatch::new(
                Direction::EmittedButUndeclared,
                &format!("{path}.{key}"),
                "",
            ));
        }
    }
    for (name, sub) in &declared {
        let child = format!("{path}.{name}");
        match map.get(*name) {
            Some(value) => compare(root, sub, value, &child, out),
            None => out.push(Mismatch::new(Direction::DeclaredButNotEmitted, &child, "")),
        }
    }
}

/// Gathers the properties an object's schema declares: its own, and those of each
/// alternative of its `oneOf` and `anyOf` that selects the object.
fn collect_declared<'a>(
    root: &'a Value,
    node: &'a Value,
    map: &Map<String, Value>,
    path: &str,
    declared: &mut Vec<(&'a str, &'a Value)>,
    out: &mut Vec<Mismatch>,
) {
    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        declared.extend(properties.iter().map(|(name, sub)| (name.as_str(), sub)));
    }
    for keyword in ["oneOf", "anyOf"] {
        let Some(alternatives) = node.get(keyword).and_then(Value::as_array) else {
            continue;
        };
        let mut selected = Vec::new();
        for alternative in alternatives {
            match resolve(root, alternative) {
                Ok(alternative) if selects(alternative, map) => selected.push(alternative),
                Ok(_) => {}
                Err(detail) => out.push(Mismatch::new(Direction::Unmodelled, path, &detail)),
            }
        }
        if selected.is_empty() {
            let detail = format!(
                "none of the {} {keyword} alternatives selects this value",
                alternatives.len()
            );
            out.push(Mismatch::new(Direction::NoAlternative, path, &detail));
        }
        for alternative in selected {
            report_unmodelled(alternative, path, out);
            collect_declared(root, alternative, map, path, declared, out);
        }
    }
}

/// The position of every schema node that carries a `oneOf` or `anyOf`. Keys whose
/// values are data rather than schema are not entered.
fn combinator_nodes(node: &Value, position: &str, out: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            if map.contains_key("oneOf") || map.contains_key("anyOf") {
                out.push(position.to_owned());
            }
            for (key, child) in map {
                if !matches!(key.as_str(), "enum" | "const" | "default" | "examples") {
                    combinator_nodes(child, &format!("{position}.{key}"), out);
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                combinator_nodes(item, &format!("{position}[{index}]"), out);
            }
        }
        _ => {}
    }
}

/// The paths of arrays that are empty, whose items a comparison would never reach.
pub(super) fn empty_arrays(value: &Value, path: &str, out: &mut Vec<String>) {
    match value {
        Value::Array(items) => {
            if items.is_empty() {
                out.push(path.to_owned());
            }
            for (index, item) in items.iter().enumerate() {
                empty_arrays(item, &format!("{path}[{index}]"), out);
            }
        }
        Value::Object(map) => {
            for (key, child) in map {
                empty_arrays(child, &format!("{path}.{key}"), out);
            }
        }
        _ => {}
    }
}

/// The `oneOf`/`anyOf` nodes a group's samples cannot reach through their own
/// alternative, with one value per alternative, keyed by the property the node sits
/// under, as a dotted path of property names from the top of the data. A sample serialises one alternative of each node, so the rest are compared
/// through these values. The test fails when a schema gains a node this does not list,
/// or an alternative that none of its values selects.
fn alternative_values(group: &str) -> Vec<(&'static str, Vec<Value>)> {
    let mut nodes = vec![("productIdentifier", identifier_alternatives())];
    if group == "battery" {
        nodes.push(("stateOfHealth", state_of_health_alternatives()));
        nodes.push((
            "carbonFootprintDeclaration.manufacturingPlantIdentifier",
            plant_alternatives(),
        ));
    }
    nodes
}

/// The node a dotted path of property names reaches, walking each name through `properties`.
fn node_at<'a>(schema: &'a Value, dotted: &str) -> Option<&'a Value> {
    dotted
        .split('.')
        .try_fold(schema, |node, name| node.get("properties")?.get(name))
}

/// The plant identifier in each of the two schemes the type holds.
fn plant_alternatives() -> Vec<Value> {
    vec![
        serde_json::to_value(
            crate::identifier::ActorIdentifier::iso6523(
                crate::identifier::Icd::lei(),
                "529900T8BM49AURSDO55",
            )
            .expect("an LEI"),
        )
        .expect("serialises"),
        serde_json::to_value(crate::identifier::ActorIdentifier::gs1(
            crate::identifier::GlnAi::Location,
            crate::identifier::Gln::parse("4012345000009").expect("a valid GLN"),
        ))
        .expect("serialises"),
    ]
}

fn identifier_alternatives() -> Vec<Value> {
    vec![
        serde_json::to_value(gs1_identifier()).expect("serialises"),
        serde_json::to_value(
            ProductIdentifier::identification_link("https://example.com/id/09506000134352")
                .expect("an absolute web URL"),
        )
        .expect("serialises"),
        serde_json::to_value(ProductIdentifier::did("did:web:example.com").expect("a web DID"))
            .expect("serialises"),
    ]
}

fn state_of_health_alternatives() -> Vec<Value> {
    vec![
        serde_json::to_value(StateOfHealth::ElectricVehicle { soce_pct: 98.0 })
            .expect("serialises"),
        serde_json::to_value(StateOfHealth::StationaryOrLmt {
            remaining_capacity_pct: Some(90.0),
            remaining_capacity_ah: Some(88.5),
            remaining_power_capability_pct: Some(88.0),
            remaining_power_capability_w: Some(3100.0),
            remaining_round_trip_efficiency_pct: Some(91.0),
            self_discharge_rate_pct_per_month: Some(2.0),
            self_discharge_rate_series: Some(crate::test_support::sample_self_discharge_series()),
            ohmic_resistance_mohm: Some(1.5),
        })
        .expect("serialises"),
    ]
}

/// The mismatches for one payload: the payload against the schema, then each
/// alternative value the group lists, compared at its property. Sorted by path.
pub(in crate::product_group::tests) fn mismatches(
    schema: &Value,
    group: &str,
    payload: &Value,
) -> Vec<Mismatch> {
    let mut out = Vec::new();
    compare(schema, schema, payload, "$", &mut out);
    for (name, values) in alternative_values(group) {
        let Some(node) = node_at(schema, name) else {
            continue;
        };
        for value in &values {
            compare(schema, node, value, &format!("$.{name}"), &mut out);
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Fails when a group's `oneOf`/`anyOf` nodes are not the ones `alternative_values`
/// lists, or when one of a node's alternatives is selected by none of its values.
pub(super) fn assert_alternatives_covered(schema: &Value, group: &str) {
    let table = alternative_values(group);
    let mut found = Vec::new();
    combinator_nodes(schema, "$", &mut found);
    let mut expected: Vec<String> = table
        .iter()
        .map(|(name, _)| format!("$.properties.{}", name.replace('.', ".properties.")))
        .collect();
    found.sort();
    expected.sort();
    assert_eq!(
        found, expected,
        "{group}: the schema's oneOf/anyOf nodes are not the ones alternative_values lists; \
         give a new node its values there"
    );
    for (name, values) in &table {
        let node = node_at(schema, name).expect("checked above");
        for keyword in ["oneOf", "anyOf"] {
            let Some(alternatives) = node.get(keyword).and_then(Value::as_array) else {
                continue;
            };
            for alternative in alternatives {
                let alternative = resolve(schema, alternative).expect("a resolvable alternative");
                assert!(
                    values.iter().any(|value| value
                        .as_object()
                        .is_some_and(|map| selects(alternative, map))),
                    "{group}: no value listed for {name} selects one of its {keyword} alternatives"
                );
            }
        }
    }
}

pub(super) fn group_key(sample: &ProductGroupData) -> String {
    sample.product_group().wire_str().to_owned()
}

/// A sample's JSON as a schema validates it: the product group tag stripped.
pub(in crate::product_group::tests) fn payload_of(sample: &ProductGroupData) -> Value {
    let mut value = serde_json::to_value(sample).expect("serialise product group data");
    value
        .as_object_mut()
        .expect("product group data serialises to an object")
        .remove("productGroup");
    value
}

/// The version the catalog names as current for a group.
pub(in crate::product_group::tests) fn current_version(group: &str) -> String {
    ProductGroupCatalog::new()
        .resolve_schema_version(group, None)
        .unwrap_or_else(|| panic!("no catalog entry for {group}"))
}

pub(super) fn current_schema(group: &str) -> Value {
    let version = current_version(group);
    let version: Version = version.parse().expect("a semver version");
    let registry = VersionedSchemaRegistry::new();
    let text = registry
        .get(group, &version)
        .unwrap_or_else(|| panic!("no embedded schema for {group} v{version}"));
    serde_json::from_str(text).expect("an embedded schema is JSON")
}
