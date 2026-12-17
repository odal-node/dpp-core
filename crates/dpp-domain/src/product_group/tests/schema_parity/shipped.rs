//! Helpers for the parity tests that drive every shipped schema version.
//!
//! A shipped `(product group, version)` is paired with its frozen document under
//! `tests/fixtures/schema-compat`. A probe is written into a copy of that document, and the copy
//! is judged twice: by the version's schema, and by a stored read through `Passport::from_stored`.
//! Frozen documents hold only required members, so `materialise` inserts the minimal value of each
//! absent ancestor on the way to a probe. `minimal_value` is ported from `tests/schema_compat.rs`,
//! which an in-crate test cannot import.

use semver::Version;
use serde_json::{Map, Value};

use crate::catalog::ProductGroupCatalog;
use crate::error::dpp::DppError;
use crate::passport::Passport;
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::schemas::VersionedSchemaRegistry;
use crate::schemas::lens::LensRegistry;

/// One step of a path into a document: an object property or an array item.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum PathPart {
    Property(String),
    Item(usize),
}

/// Versions whose frozen document no stored read returns with typed product-group data, with the
/// reason.
///
/// Battery documents before v2.5.0 have no `batteryType`. v2.5.0 made it required, and no lens
/// can supply a category for a record that predates the requirement. Listed exactly, so the set
/// can neither grow nor shrink unnoticed.
pub(super) const NOT_TYPED_READABLE: &[(&str, &str, &str)] = &[
    (
        "battery",
        "1.0.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
    (
        "battery",
        "2.0.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
    (
        "battery",
        "2.1.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
    (
        "battery",
        "2.2.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
    (
        "battery",
        "2.3.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
    (
        "battery",
        "2.4.0",
        "no batteryType, which v2.5.0 requires and no lens can supply",
    ),
];

/// Every shipped `(product group, version)`, sorted.
pub(super) fn shipped_versions(registry: &VersionedSchemaRegistry) -> Vec<(String, Version)> {
    let mut out: Vec<(String, Version)> = registry
        .list()
        .into_iter()
        .map(|(group, version)| (group.to_owned(), version.clone()))
        .collect();
    out.sort();
    out
}

/// The embedded schema for a shipped version, as JSON.
pub(super) fn schema_of(
    registry: &VersionedSchemaRegistry,
    group: &str,
    version: &Version,
) -> Value {
    let text = registry
        .get(group, version)
        .expect("a listed version has an embedded schema");
    serde_json::from_str(text).expect("an embedded schema is JSON")
}

/// The frozen document for a shipped version: the product-group payload, without its tag.
pub(super) fn frozen_document(group: &str, version: &Version) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/schema-compat")
        .join(group)
        .join(format!("v{version}.json"));
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("no frozen document at {}: {e}", path.display()));
    serde_json::from_str(&raw).expect("a frozen document is JSON")
}

/// A stored passport wrapping a product-group payload, built the way the frozen-document test
/// builds one. The payload carries its product-group tag here, as `ProductGroupData` expects.
pub(super) fn stored_passport(group: &str, version: &str, mut payload: Value) -> Value {
    let tag = ProductGroup::from_wire_tag(group).wire_str().to_owned();
    payload
        .as_object_mut()
        .expect("a payload is a JSON object")
        .insert("productGroup".to_owned(), Value::String(tag.clone()));
    serde_json::json!({
        "id": "01926b7e-0000-7000-8000-000000000000",
        "batchId": null,
        "productName": "Compatibility fixture",
        "productGroup": tag,
        "manufacturer": { "name": "Example GmbH", "address": "Example Str. 1, Berlin" },
        "materials": [],
        "co2ePerUnit": null,
        "repairabilityScore": null,
        "productGroupData": payload,
        "status": "draft",
        "qrCodeUrl": null,
        "jwsSignature": null,
        "createdAt": "2024-01-01T00:00:00Z",
        "updatedAt": "2024-01-01T00:00:00Z",
        "publishedAt": null,
        "schemaVersion": version,
        "retentionLocked": false,
    })
}

/// A stored read of `payload`, recorded under `version`, as `Passport::from_stored` returns it.
///
/// An older version reaches the current types through its lens, which is how a stored document of
/// that version is read.
pub(super) fn stored_read(
    group: &str,
    version: &str,
    payload: Value,
) -> Result<Passport, DppError> {
    Passport::from_stored(
        stored_passport(group, version, payload),
        &LensRegistry::new(),
        &ProductGroupCatalog::new(),
    )
}

/// Whether a read passport carries its product-group data typed.
pub(super) fn is_typed(passport: &Passport) -> bool {
    !matches!(
        passport.product_group_data,
        Some(ProductGroupData::Unread { .. })
    )
}

/// Whether a stored read of `payload` returns a passport with typed product-group data.
///
/// A payload the recorded schema accepts but the typed model refuses is returned as
/// `ProductGroupData::Unread`. That is a read, not a typed one, so it does not count.
pub(super) fn stored_read_accepts(group: &str, version: &str, payload: Value) -> bool {
    stored_read(group, version, payload).is_ok_and(|passport| is_typed(&passport))
}

/// A copy of `frozen` with `leaf` at `parts`, materialised against `schema`.
pub(super) fn with_leaf(schema: &Value, frozen: &Value, parts: &[PathPart], leaf: Value) -> Value {
    let mut doc = frozen.clone();
    materialise(schema, schema, &mut doc, parts, leaf);
    doc
}

/// Put `leaf` at `parts` in `doc`. An absent ancestor, or an array too short for its index, first
/// takes the minimal value of its schema node, so the result carries only what the schema requires
/// on the way to the leaf.
fn materialise(root: &Value, node: &Value, doc: &mut Value, parts: &[PathPart], leaf: Value) {
    let Some((part, rest)) = parts.split_first() else {
        *doc = leaf;
        return;
    };
    let node = resolve(root, node);
    match part {
        PathPart::Property(name) => {
            if !doc.is_object() {
                *doc = minimal_document(node, root);
            }
            let child = property_schema(root, node, name)
                .unwrap_or_else(|| panic!("the schema declares no property `{name}` here"));
            let object = doc.as_object_mut().expect("made an object above");
            let slot = object
                .entry(name.clone())
                .or_insert_with(|| minimal_value(child, root));
            materialise(root, child, slot, rest, leaf);
        }
        PathPart::Item(index) => {
            if !doc.is_array() {
                *doc = Value::Array(Vec::new());
            }
            let array = doc.as_array_mut().expect("made an array above");
            while array.len() <= *index {
                let item = item_schema(node, array.len());
                array.push(minimal_value(item, root));
            }
            let item = item_schema(node, *index);
            materialise(root, item, &mut array[*index], rest, leaf);
        }
    }
}

/// The schema of property `name` on `node`, looking through `allOf`, `anyOf` and `oneOf`.
pub(super) fn property_schema<'a>(
    root: &'a Value,
    node: &'a Value,
    name: &str,
) -> Option<&'a Value> {
    let node = resolve(root, node);
    if let Some(child) = node.get("properties").and_then(|p| p.get(name)) {
        return Some(child);
    }
    for keyword in ["allOf", "anyOf", "oneOf"] {
        for alternative in node
            .get(keyword)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(found) = property_schema(root, alternative, name) {
                return Some(found);
            }
        }
    }
    None
}

/// The schema of array item `index` on `node`: the single `items` schema, or a tuple member.
pub(super) fn item_schema(node: &Value, index: usize) -> &Value {
    match node.get("items") {
        Some(Value::Array(tuple)) => tuple
            .get(index)
            .unwrap_or_else(|| panic!("the schema declares no array item {index}")),
        Some(items) => items,
        None => panic!("the schema declares no items here"),
    }
}

/// Follow a local `$ref` to the schema node it names.
pub(super) fn resolve<'a>(root: &'a Value, node: &'a Value) -> &'a Value {
    let mut node = node;
    for _ in 0..16 {
        let Some(reference) = node.get("$ref") else {
            return node;
        };
        let target = reference
            .as_str()
            .and_then(|reference| reference.strip_prefix('#'))
            .unwrap_or_else(|| panic!("a non-local $ref: {reference}"));
        node = root
            .pointer(target)
            .unwrap_or_else(|| panic!("a $ref that does not resolve: {reference}"));
    }
    panic!("a $ref chain longer than 16 hops")
}

/// The smallest value a property schema accepts: a first enum or const member, the first
/// alternative of a combinator, or the required members of an object.
pub(super) fn minimal_value(prop: &Value, root: &Value) -> Value {
    if prop.get("$ref").is_some() {
        return minimal_value(resolve(root, prop), root);
    }
    // A closed set answers the question for us, and is the only source that can be trusted for a
    // value with no other constraint.
    if let Some(first) = prop
        .get("enum")
        .and_then(Value::as_array)
        .and_then(|e| e.first())
    {
        return first.clone();
    }
    if let Some(constant) = prop.get("const") {
        return constant.clone();
    }
    for keyword in ["allOf", "anyOf", "oneOf"] {
        if let Some(first) = prop
            .get(keyword)
            .and_then(Value::as_array)
            .and_then(|v| v.first())
        {
            return minimal_value(first, root);
        }
    }

    match prop.get("type").and_then(Value::as_str) {
        Some("string") => Value::String(minimal_string(prop)),
        Some("integer") => Value::from(
            prop.get("minimum")
                .and_then(Value::as_i64)
                .unwrap_or(1)
                .max(0),
        ),
        Some("number") => Value::from(prop.get("minimum").and_then(Value::as_f64).unwrap_or(1.0)),
        Some("boolean") => Value::Bool(false),
        Some("array") => {
            let min = prop.get("minItems").and_then(Value::as_u64).unwrap_or(0);
            let items = prop
                .get("items")
                .map_or_else(|| Value::Null, |items| minimal_value(items, root));
            Value::Array((0..min).map(|_| items.clone()).collect())
        }
        Some("object") => minimal_document(prop, root),
        // No `type`: an object with `properties` is still an object.
        _ if prop.get("properties").is_some() => minimal_document(prop, root),
        _ => Value::Null,
    }
}

/// An object holding the required members of an object schema, each at its minimal value.
fn minimal_document(schema: &Value, root: &Value) -> Value {
    let properties = schema.get("properties").and_then(Value::as_object);
    let required = schema
        .get("required")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut out = Map::new();
    for name in required.iter().filter_map(Value::as_str) {
        let Some(prop) = properties.and_then(|p| p.get(name)) else {
            continue;
        };
        out.insert(name.to_owned(), minimal_value(prop, root));
    }
    Value::Object(out)
}

/// Representative values for the patterns these schemas use. An unknown pattern yields a marker
/// that fails validation, so the path is reported as not fixturable rather than guessed at.
const PATTERN_VALUES: &[(&str, &str)] = &[
    // A GTIN-14 whose check digit is valid, since `Gtin::parse` verifies it on read.
    (r"^[0-9]{14}$", "09506000134352"),
    // ISO 3166-1 alpha-2.
    (r"^[A-Z]{2}$", "DE"),
];

fn minimal_string(prop: &Value) -> String {
    match prop.get("format").and_then(Value::as_str) {
        Some("date") => return "2024-01-01".to_owned(),
        Some("date-time") => return "2024-01-01T00:00:00Z".to_owned(),
        Some("uri") => return "https://example.com/".to_owned(),
        Some("email") => return "someone@example.com".to_owned(),
        _ => {}
    }
    if let Some(pattern) = prop.get("pattern").and_then(Value::as_str) {
        return PATTERN_VALUES
            .iter()
            .find(|(p, _)| *p == pattern)
            .map_or_else(
                || format!("UNKNOWN-PATTERN-AUTHOR-BY-HAND<{pattern}>"),
                |(_, v)| (*v).to_owned(),
            );
    }
    let min = prop.get("minLength").and_then(Value::as_u64).unwrap_or(1);
    let base = "x".repeat(usize::try_from(min.max(1)).unwrap_or(1));
    match prop.get("maxLength").and_then(Value::as_u64) {
        Some(max) if (base.len() as u64) > max => "x".repeat(usize::try_from(max).unwrap_or(1)),
        _ => base,
    }
}
