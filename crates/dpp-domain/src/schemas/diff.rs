//! [`SchemaDiff`] — what changed between two versions of one schema.
//!
//! # Why this exists
//!
//! A schema version bump leaves no machine-readable record of what it changed.
//! The CHANGELOG entry beside it is written by hand, which makes it exactly the
//! restated claim this repository's discipline exists to prevent: the schema is
//! the fact, the prose is a copy, and copies drift.
//!
//! Three readers want the answer and none of them have it today. A reviewer
//! works out whether a bump is additive by reading raw JSON. The CHANGELOG is
//! the only record, so it is also the only thing that can be wrong. And a
//! downstream consumer repinning against a new release has no way to see which
//! product groups a schema bump touched except by diffing the files.
//!
//! # What this is not
//!
//! **Not a compatibility judgement.** `schema_compat.rs` owns the question of
//! whether a stored document still reads, and it owns it with frozen fixtures
//! rather than inference. This reports *what* changed and says nothing about
//! whether the change was allowed — two answers to one question is how they come
//! to disagree.
//!
//! It is also not a general JSON-Schema differ. It walks `properties` and
//! `required` at every level, through an array's `items` and through a `$ref` into the same
//! document, which is where a schema states its obligations, and ignores the rest of the
//! vocabulary. A changed `x-disclosure` is not listed either.
//!
//! **The known blind spot is the combinators.** A property declared with
//! `oneOf`, `anyOf` or `allOf` is reported as added, removed or retyped, but the
//! branches themselves are not walked — battery's `stateOfHealth` is the live
//! example. Adding a field inside one branch therefore shows as no change at
//! all. Walking branches means deciding which branch corresponds to which across
//! two versions, and a wrong pairing produces a confidently wrong diff, which is
//! worse than a gap this comment names.

use std::collections::{BTreeMap, BTreeSet};
use std::ptr;

use serde_json::Value;

use super::change::{CONSTRAINT_KEYWORDS, ChangeKind, PropertyChange};

/// Everything that changed between two versions of one schema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SchemaDiff {
    /// Property-level changes, ordered by path.
    pub properties: Vec<PropertyChange>,
    /// Properties that became required: a bare name at the root, `parent/child`
    /// inside an object and `list/[]/child` inside an array's items.
    pub required_added: Vec<String>,
    /// Properties that stopped being required, named as in [`Self::required_added`].
    pub required_removed: Vec<String>,
}

impl SchemaDiff {
    /// Whether the two versions declare the same properties and requirements.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.properties.is_empty()
            && self.required_added.is_empty()
            && self.required_removed.is_empty()
    }

    /// Whether every change only adds — no removal, no type change, no tightened
    /// constraint, no newly required property.
    ///
    /// Reported, never enforced: the additive-only rule is written down in
    /// `docs/architecture/PERSISTED-SHAPES.md` and gated by the compatibility
    /// fixtures, which test whether stored documents still read rather than
    /// inferring it from shape. This is the shape signal beside that answer, not
    /// a second answer.
    #[must_use]
    pub fn is_purely_additive(&self) -> bool {
        self.required_added.is_empty()
            && self.required_removed.is_empty()
            && self.properties.iter().all(|c| c.kind == ChangeKind::Added)
    }
}

/// Diff two schema documents of the same family.
///
/// `prev` and `next` are whole JSON Schema documents. Walks `properties`
/// recursively — through nested objects, an array's `items` and a `$ref` into the same
/// document — so a field added inside a sub-object is reported at its full path rather than
/// as a change to the object containing it.
#[must_use]
pub fn diff_schemas(prev: &Value, next: &Value) -> SchemaDiff {
    let mut diff = SchemaDiff::default();
    walk(
        Side::root(prev),
        Side::root(next),
        "",
        &mut vec![(prev, next)],
        &mut diff,
    );

    diff.properties.sort_by(|a, b| a.path.cmp(&b.path));
    diff.required_added.sort();
    diff.required_removed.sort();
    diff
}

/// A subschema of one version, with the document its `$ref`s point into.
#[derive(Clone, Copy)]
struct Side<'a> {
    root: &'a Value,
    schema: &'a Value,
}

impl<'a> Side<'a> {
    const fn root(document: &'a Value) -> Self {
        Self {
            root: document,
            schema: document,
        }
    }

    /// `schema`, which stands inside this one, or the definition its `$ref` names.
    fn at(self, schema: &'a Value) -> Self {
        let target = schema.get("$ref").and_then(Value::as_str);
        let definition = target
            .and_then(|target| target.strip_prefix('#'))
            .and_then(|name| self.root.pointer(name));
        Self {
            schema: definition.unwrap_or(schema),
            ..self
        }
    }

    fn items(self) -> Option<Self> {
        self.schema.get("items").map(|items| self.at(items))
    }

    fn properties(self) -> BTreeMap<&'a str, Self> {
        self.schema
            .get("properties")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .map(|(name, schema)| (name.as_str(), self.at(schema)))
            .collect()
    }
}

/// The pairs of subschemas that the comparison is inside of.
type Open<'a> = Vec<(&'a Value, &'a Value)>;

/// Compare the `required` lists of two subschemas at one level, recording each
/// difference under its full path.
///
/// A requirement inside a sub-object or an array's items binds every document that
/// has the object or a row, so it is as much a change of obligation as one at the
/// root: reading only the root reported a dropped line-level requirement as no
/// change at all.
fn compare_required(prev: &Value, next: &Value, prefix: &str, diff: &mut SchemaDiff) {
    let before = required_set(prev);
    let after = required_set(next);
    diff.required_added
        .extend(after.difference(&before).map(|name| join(prefix, name)));
    diff.required_removed
        .extend(before.difference(&after).map(|name| join(prefix, name)));
}

fn required_set(schema: &Value) -> BTreeSet<String> {
    schema
        .get("required")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Compare the `properties` maps of two subschemas, recursing into each shared
/// property.
fn walk<'a>(
    prev: Side<'a>,
    next: Side<'a>,
    prefix: &str,
    open: &mut Open<'a>,
    diff: &mut SchemaDiff,
) {
    compare_required(prev.schema, next.schema, prefix, diff);

    let prev_props = prev.properties();
    let next_props = next.properties();

    for (name, next_prop) in &next_props {
        let path = join(prefix, name);
        match prev_props.get(name) {
            None => diff.properties.push(PropertyChange {
                path,
                kind: ChangeKind::Added,
                before: String::new(),
                after: type_of(next_prop.schema),
            }),
            Some(prev_prop) => compare(*prev_prop, *next_prop, &path, open, diff),
        }
    }

    for (name, prev_prop) in &prev_props {
        if !next_props.contains_key(name) {
            diff.properties.push(PropertyChange {
                path: join(prefix, name),
                kind: ChangeKind::Removed,
                before: type_of(prev_prop.schema),
                after: String::new(),
            });
        }
    }
}

/// Compare a property or an entry of an array that both versions have, and what is inside it: an
/// object's properties and an array's `items`, so that a nested addition is not invisible.
///
/// A definition can contain itself. The same two subschemas met again inside themselves say nothing
/// new, so the comparison ends there. It looks at the pair, because one version can write a
/// definition out where the other points to it.
fn compare<'a>(
    prev: Side<'a>,
    next: Side<'a>,
    path: &str,
    open: &mut Open<'a>,
    diff: &mut SchemaDiff,
) {
    let is_this_pair =
        |(p, n): &(&Value, &Value)| ptr::eq(*p, prev.schema) && ptr::eq(*n, next.schema);
    if open.iter().any(is_this_pair) {
        return;
    }
    open.push((prev.schema, next.schema));
    compare_property(prev.schema, next.schema, path, diff);
    walk(prev, next, path, open, diff);
    if let (Some(p), Some(n)) = (prev.items(), next.items()) {
        compare(p, n, &join(path, "[]"), open, diff);
    }
    open.pop();
}

/// Type and constraint comparison for one property present in both versions.
fn compare_property(prev: &Value, next: &Value, path: &str, diff: &mut SchemaDiff) {
    let (before_type, after_type) = (type_of(prev), type_of(next));
    if before_type != after_type {
        diff.properties.push(PropertyChange {
            path: path.to_owned(),
            kind: ChangeKind::TypeChanged,
            before: before_type,
            after: after_type,
        });
    }

    for keyword in CONSTRAINT_KEYWORDS {
        let before = prev.get(*keyword);
        let after = next.get(*keyword);
        if before != after {
            diff.properties.push(PropertyChange {
                path: path.to_owned(),
                kind: ChangeKind::ConstraintChanged,
                before: render_constraint(keyword, before),
                after: render_constraint(keyword, after),
            });
        }
    }
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() {
        name.to_owned()
    } else {
        format!("{prefix}/{name}")
    }
}

/// A property's declared type, rendered. Empty where the subschema declares
/// none, which a bare `enum` legitimately does.
fn type_of(prop: &Value) -> String {
    match prop.get("type") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            let parts: Vec<&str> = a.iter().filter_map(Value::as_str).collect();
            parts.join("|")
        }
        _ => String::new(),
    }
}

fn render_constraint(keyword: &str, value: Option<&Value>) -> String {
    match value {
        None => String::new(),
        Some(v) => format!("{keyword}={v}"),
    }
}
