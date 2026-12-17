//! The GS1 identifier paths a schema declares, found by walking it, and the check-digit mutation.

use std::collections::BTreeSet;

use serde_json::Value;

use super::shipped::PathPart;

const MAX_REF_HOPS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum IdentifierKind {
    Gln,
    Gtin,
}

impl IdentifierKind {
    pub(super) fn value_member(self) -> &'static str {
        match self {
            Self::Gln => "gln",
            Self::Gtin => "gtin",
        }
    }

    pub(super) fn digits(self) -> usize {
        match self {
            Self::Gln => 13,
            Self::Gtin => 14,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct IdentifierPath {
    /// The object holding the identifier, or for a bare identifier the member that is the value.
    pub(super) path: Vec<String>,
    pub(super) kind: IdentifierKind,
    /// A bare identifier is a digit string in a member with no `scheme` beside it, as the root
    /// `gtin` of the oldest schemas. The identifier is that string, not an object holding it.
    pub(super) bare: bool,
}

impl IdentifierPath {
    /// The path dotted, for a table entry and for a failure message.
    pub(super) fn dotted(&self) -> String {
        self.path.join(".")
    }

    /// The path as the frozen document is addressed. An array item is the first one, the only
    /// item a frozen document holds.
    pub(super) fn parts(&self) -> Vec<PathPart> {
        self.path
            .iter()
            .map(|segment| {
                if segment.as_str() == "*" {
                    PathPart::Item(0)
                } else {
                    PathPart::Property(segment.clone())
                }
            })
            .collect()
    }
}

pub(super) fn resolve_schema<'a>(root: &'a Value, mut node: &'a Value) -> &'a Value {
    for _ in 0..MAX_REF_HOPS {
        let Some(reference) = node.get("$ref").and_then(Value::as_str) else {
            return node;
        };
        let pointer = reference
            .strip_prefix('#')
            .unwrap_or_else(|| panic!("identifier parity only supports local $refs: {reference}"));
        node = root
            .pointer(pointer)
            .unwrap_or_else(|| panic!("unresolved schema $ref {reference}"));
    }
    panic!("schema $ref chain exceeds {MAX_REF_HOPS} hops")
}

fn digit_pattern(root: &Value, schema: &Value, digits: usize) -> bool {
    let schema = resolve_schema(root, schema);
    schema
        .get("pattern")
        .and_then(Value::as_str)
        .is_some_and(|pattern| pattern.contains(&format!("[0-9]{{{digits}}}")))
}

fn identifier_kinds(root: &Value, node: &Value, out: &mut BTreeSet<IdentifierKind>, depth: usize) {
    assert!(
        depth <= MAX_REF_HOPS,
        "identifier schema nesting is too deep"
    );
    let node = resolve_schema(root, node);

    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        let scheme = properties
            .get("scheme")
            .map(|schema| resolve_schema(root, schema));
        if scheme.and_then(|schema| schema.get("const")) == Some(&Value::String("gs1".into())) {
            if properties
                .get("gtin")
                .is_some_and(|schema| digit_pattern(root, schema, IdentifierKind::Gtin.digits()))
            {
                out.insert(IdentifierKind::Gtin);
            }
            if properties
                .get("gln")
                .is_some_and(|schema| digit_pattern(root, schema, IdentifierKind::Gln.digits()))
            {
                out.insert(IdentifierKind::Gln);
            }
        }
    }

    for keyword in ["oneOf", "anyOf", "allOf"] {
        if let Some(alternatives) = node.get(keyword).and_then(Value::as_array) {
            for alternative in alternatives {
                identifier_kinds(root, alternative, out, depth + 1);
            }
        }
    }
}

fn walk_schema(
    root: &Value,
    node: &Value,
    path: &mut Vec<String>,
    ref_stack: &mut Vec<String>,
    found: &mut BTreeSet<IdentifierPath>,
) {
    if let Some(reference) = node.get("$ref").and_then(Value::as_str) {
        if ref_stack.iter().any(|seen| seen == reference) {
            return;
        }
        let pointer = reference
            .strip_prefix('#')
            .unwrap_or_else(|| panic!("identifier parity only supports local $refs: {reference}"));
        let target = root
            .pointer(pointer)
            .unwrap_or_else(|| panic!("unresolved schema $ref {reference}"));
        ref_stack.push(reference.to_owned());
        walk_schema(root, target, path, ref_stack, found);
        ref_stack.pop();
        return;
    }

    let mut kinds = BTreeSet::new();
    identifier_kinds(root, node, &mut kinds, 0);
    found.extend(kinds.into_iter().map(|kind| IdentifierPath {
        path: path.clone(),
        kind,
        bare: false,
    }));

    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        // A member with no `scheme` beside it can hold a bare identifier. A member of an object
        // that has a `scheme` is part of an object identifier, found above.
        let has_scheme = properties.contains_key("scheme");
        for (name, property) in properties {
            if !has_scheme {
                for kind in [IdentifierKind::Gtin, IdentifierKind::Gln] {
                    if name.as_str() == kind.value_member()
                        && digit_pattern(root, property, kind.digits())
                    {
                        let mut bare_path = path.clone();
                        bare_path.push(name.clone());
                        found.insert(IdentifierPath {
                            path: bare_path,
                            kind,
                            bare: true,
                        });
                    }
                }
            }
            path.push(name.clone());
            walk_schema(root, property, path, ref_stack, found);
            path.pop();
        }
    }
    if let Some(items) = node.get("items") {
        path.push("*".to_owned());
        walk_schema(root, items, path, ref_stack, found);
        path.pop();
    }
    for keyword in ["oneOf", "anyOf", "allOf"] {
        if let Some(alternatives) = node.get(keyword).and_then(Value::as_array) {
            for alternative in alternatives {
                walk_schema(root, alternative, path, ref_stack, found);
            }
        }
    }
}

pub(super) fn schema_identifier_paths(schema: &Value) -> Vec<IdentifierPath> {
    let mut paths = BTreeSet::new();
    walk_schema(schema, schema, &mut Vec::new(), &mut Vec::new(), &mut paths);
    paths.into_iter().collect()
}

pub(super) fn wrong_check_digit(value: &str) -> String {
    let (body, last) = value.split_at(value.len() - 1);
    let replacement = if last == "0" { "1" } else { "0" };
    format!("{body}{replacement}")
}
