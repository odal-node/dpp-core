#![no_main]
//! What each reader is shown of a passport. The fuzzer rearranges a passport of any
//! product group, says it is of any schema version, and the target takes the view of every
//! set of classes a reader has, typed (`redact_passport`) and as JSON (`filter_by_classes`).
//! Property: no view holds a value outside its classes. What it may hold is read here
//! from the schema's own `x-disclosure` marks and the envelope's table, not from the policy
//! the views are built with, so a mistake in that policy is not repeated in the check.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use arbitrary::Arbitrary;
use dpp_domain::access::{ProductGroupAccessPolicy, filter_by_classes, redact_passport};
use dpp_domain::disclosure::PASSPORT_FIELD_DISCLOSURE;
use dpp_domain::passport::PASSPORT_PROOF_FIELDS;
use dpp_domain::{Disclosure, DisclosureSet, Passport, ProductGroup, ProductGroupCatalog};
use dpp_tests::fixtures::{
    passport_with, schema_compat_fixture, schema_for, with_restricted_envelope_members,
    with_restricted_members,
};
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

const AUTHORITY: DisclosureSet =
    DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Conformity]);
/// The names of the classes a reader has.
type Names = &'static [&'static str];
/// What the readers of a battery see, and what a business reads of another product. The names are
/// written out, so a mistake in `DisclosureSet` is not repeated in the check.
/// The last set is one no reader has yet: point 2 without the part numbers.
const SETS: [(DisclosureSet, Names); 6] = [
    (DisclosureSet::PUBLIC, &["public"]),
    (
        DisclosureSet::of(&[Disclosure::Restricted, Disclosure::Individual]),
        &[
            "public",
            "restricted",
            "composition",
            "parts",
            "dismantling",
            "safety",
            "individual",
        ],
    ),
    (
        AUTHORITY,
        &[
            "public",
            "restricted",
            "composition",
            "parts",
            "dismantling",
            "safety",
            "conformity",
        ],
    ),
    (
        DisclosureSet::of(&[Disclosure::Restricted]),
        &[
            "public",
            "restricted",
            "composition",
            "parts",
            "dismantling",
            "safety",
        ],
    ),
    (
        DisclosureSet::of(&[Disclosure::Individual]),
        &["public", "individual"],
    ),
    (
        DisclosureSet::of(&[
            Disclosure::Composition,
            Disclosure::Dismantling,
            Disclosure::Safety,
        ]),
        &["public", "composition", "dismantling", "safety"],
    ),
];
const UNKNOWN_VERSION: &str = "99.0.0";

#[derive(Arbitrary, Debug)]
struct Input {
    group: u8,
    version: u8,
    visible: u8,
    /// Which of the two views is taken. One a run: the typed one reads the schema each time.
    typed: bool,
    edits: Vec<Edit>,
}

#[derive(Arbitrary, Debug)]
struct Edit {
    place: u16,
    change: Change,
}

#[derive(Arbitrary, Debug)]
enum Change {
    Replace(Leaf),
    /// Under a name one of the group's schemas or the envelope uses.
    Insert(u16, Leaf),
    WrapInList,
    Remove(u16),
}

#[derive(Arbitrary, Debug)]
enum Leaf {
    Text(u8),
    Number(i16),
    Bool(bool),
    Null,
    EmptyMap,
    EmptyList,
    /// A copy of another part of the same passport.
    Copy(u16),
}

/// A field name, and every class its schema marks a field of that name with, at any depth.
type Classes = BTreeMap<String, BTreeSet<String>>;

struct Schema {
    root: Value,
    policy: ProductGroupAccessPolicy,
    classes: Classes,
}

struct Group {
    key: String,
    /// Every version this build has a schema for, by version.
    schemas: BTreeMap<String, Schema>,
    /// Every property name in those schemas, and the envelope's classed ones.
    names: Vec<String>,
    /// A passport of the current version with as many of its fields as could be filled.
    passport: Value,
    /// The same version with a value in every restricted place its schema has, however deep.
    /// Their types are not the typed passport's, so only the JSON view reads it.
    restricted: Value,
}

static GROUPS: LazyLock<Vec<Group>> = LazyLock::new(|| {
    ProductGroupCatalog::new()
        .all()
        .iter()
        .map(|descriptor| {
            let schemas: BTreeMap<String, Schema> = descriptor
                .schema_versions
                .iter()
                .map(|version| {
                    let root = schema_for(&descriptor.key, version);
                    let mut classes = Classes::new();
                    collect_classes(&root, &mut classes);
                    let policy = ProductGroupAccessPolicy::for_passport(&descriptor.key, version)
                        .expect("every version this build has a schema for has a policy");
                    let schema = Schema {
                        root,
                        policy,
                        classes,
                    };
                    (version.clone(), schema)
                })
                .collect();
            let mut names: BTreeSet<String> = PASSPORT_FIELD_DISCLOSURE
                .iter()
                .map(|(name, _)| (*name).to_owned())
                .collect();
            for schema in schemas.values() {
                names.extend(schema.classes.keys().cloned());
            }
            let current = &descriptor.current_schema_version;
            Group {
                restricted: restricted(&descriptor.key, current, &schemas[current]),
                passport: filled(&descriptor.key, current, &schemas[current].root),
                key: descriptor.key.clone(),
                schemas,
                names: names.into_iter().collect(),
            }
        })
        .collect()
});

/// What each reader should see is shown. A view that hid everything would pass every other
/// check here.
static SHOWN: LazyLock<()> = LazyLock::new(|| {
    for group in GROUPS.iter() {
        let key = &group.key;
        let passport: Passport =
            serde_json::from_value(group.passport.clone()).expect("the filled passport is one");
        let public = redact_passport(&passport, DisclosureSet::PUBLIC).into_value();
        let data = public.get("productGroupData").and_then(Value::as_object);
        assert!(
            public.get("productName").is_some() && data.is_some_and(|data| data.len() > 1),
            "{key}: the public is shown no passport"
        );
        let policy = &group.schemas[&passport.schema_version].policy;
        let shown =
            |visible| count(&filter_by_classes(&group.restricted, policy, visible).filtered_data);
        assert!(
            shown(AUTHORITY) > shown(DisclosureSet::PUBLIC),
            "{key}: an authority is shown no more than the public"
        );
    }
});

fn collect_classes(node: &Value, classes: &mut Classes) {
    match node {
        Value::Object(map) => {
            if let Some(Value::Object(properties)) = map.get("properties") {
                for (name, property) in properties {
                    let class = property.get("x-disclosure").and_then(Value::as_str);
                    let of_name = classes.entry(name.clone()).or_default();
                    of_name.extend(class.map(str::to_owned));
                }
            }
            for child in map.values() {
                collect_classes(child, classes);
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|child| collect_classes(child, classes)),
        _ => {}
    }
}

/// The group's fixture with every other top-level property added that the typed passport
/// can hold in one of a few plain forms.
fn filled(key: &str, version: &str, schema: &Value) -> Value {
    let group = ProductGroup::from_wire_tag(key);
    let mut passport = passport_with(&group, version, schema_compat_fixture(key, version));
    let forms = [
        json!("text"),
        json!(4242.5),
        json!(42),
        json!(true),
        json!("2026-01-01"),
        json!("2026-01-01T00:00:00Z"),
        json!(["text"]),
        json!({ "en-IE": "text" }),
    ];
    let properties = schema["properties"]
        .as_object()
        .expect("a schema's properties");
    for name in properties.keys() {
        for form in &forms {
            if passport["productGroupData"].get(name).is_some() {
                break;
            }
            let mut trial = passport.clone();
            trial["productGroupData"][name] = form.clone();
            if serde_json::from_value::<Passport>(trial.clone()).is_ok() {
                passport = trial;
            }
        }
    }
    passport
}

fn restricted(key: &str, version: &str, schema: &Schema) -> Value {
    let data = schema_compat_fixture(key, version);
    let data = with_restricted_members(data, &schema.root, &schema.policy, true);
    let mut passport = passport_with(&ProductGroup::from_wire_tag(key), version, data);
    with_restricted_envelope_members(&mut passport, &schema.policy, true);
    passport
}

fn count(value: &Value) -> usize {
    1 + match value {
        Value::Object(map) => map.values().map(count).sum(),
        Value::Array(items) => items.iter().map(count).sum(),
        _ => 0,
    }
}

/// The value at `place` in a walk of the whole document, parents before children.
fn at<'a>(value: &'a mut Value, place: &mut usize) -> Option<&'a mut Value> {
    if *place == 0 {
        return Some(value);
    }
    *place -= 1;
    match value {
        Value::Object(map) => map.values_mut().find_map(|child| at(child, place)),
        Value::Array(items) => items.iter_mut().find_map(|child| at(child, place)),
        _ => None,
    }
}

fn leaf(document: &Value, leaf: &Leaf) -> Value {
    match leaf {
        Leaf::Text(n) => json!(format!("text-{n}")),
        Leaf::Number(n) => json!(n),
        Leaf::Bool(b) => json!(b),
        Leaf::Null => Value::Null,
        Leaf::EmptyMap => json!({}),
        Leaf::EmptyList => json!([]),
        Leaf::Copy(place) => {
            let mut document = document.clone();
            let mut place = usize::from(*place) % count(&document);
            at(&mut document, &mut place)
                .map(|value| value.take())
                .unwrap_or_default()
        }
    }
}

fn apply(document: &mut Value, edit: &Edit, names: &[String]) {
    let new = match &edit.change {
        Change::Replace(new) | Change::Insert(_, new) => leaf(document, new),
        _ => Value::Null,
    };
    let name = |n: u16| names[usize::from(n) % names.len()].clone();
    let mut place = usize::from(edit.place) % count(document);
    let Some(target) = at(document, &mut place) else {
        return;
    };
    match &edit.change {
        Change::Replace(_) => *target = new,
        Change::WrapInList => *target = Value::Array(vec![target.take()]),
        Change::Insert(n, _) => {
            if let Value::Object(map) = target {
                map.insert(name(*n), new);
            }
        }
        Change::Remove(n) => {
            if let Value::Object(map) = target {
                map.remove(&name(*n));
            }
        }
    }
}

/// Whether a view for a reader of the classes `sees` must not hold what a schema marks `class`.
fn kept_from(class: &str, sees: Names) -> bool {
    !sees.contains(&class)
}

/// `node`, what its `$ref` names, and every branch it offers.
fn alternatives<'a>(root: &'a Value, node: &'a Value, found: &mut Vec<&'a Value>) {
    if found.iter().any(|seen| std::ptr::eq(*seen, node)) {
        return;
    }
    found.push(node);
    let target = node
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| root.pointer(reference.strip_prefix('#')?));
    if let Some(target) = target {
        alternatives(root, target, found);
    }
    for keyword in ["allOf", "anyOf", "oneOf"] {
        for branch in node
            .get(keyword)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            alternatives(root, branch, found);
        }
    }
}

/// Holds `value` to the marks of the schema nodes that describe it.
fn assert_shown(value: &Value, nodes: &[&Value], root: &Value, sees: Names, path: &str) {
    let mut described = Vec::new();
    for node in nodes {
        alternatives(root, node, &mut described);
    }
    // One text in several languages is one value. Its keys are not fields.
    if described
        .iter()
        .any(|node| node.get("x-multilingual") == Some(&json!(true)))
    {
        return;
    }
    match value {
        Value::Array(items) => {
            let nodes: Vec<&Value> = described.iter().filter_map(|n| n.get("items")).collect();
            for item in items {
                assert_shown(item, &nodes, root, sees, path);
            }
        }
        Value::Object(map) => {
            for (name, child) in map {
                let path = format!("{path}.{name}");
                let nodes: Vec<&Value> = described
                    .iter()
                    .filter_map(|node| node.get("properties")?.get(name))
                    .collect();
                for class in nodes.iter().filter_map(|n| n.get("x-disclosure")?.as_str()) {
                    assert!(
                        !kept_from(class, sees),
                        "a reader of {sees:?} is shown {path}, which its schema marks {class}"
                    );
                }
                assert_shown(child, &nodes, root, sees, &path);
            }
        }
        _ => {}
    }
}

fn assert_view(view: &Value, schema: &Value, sees: Names) {
    for proof in PASSPORT_PROOF_FIELDS {
        assert!(
            view.get(proof).is_none(),
            "a view carries the proof {proof}"
        );
    }
    let opened = schema
        .get("x-public-envelope-fields")
        .and_then(Value::as_array);
    for (name, class) in PASSPORT_FIELD_DISCLOSURE {
        let class = serde_json::to_value(class).expect("a class serialises");
        let class = class.as_str().expect("a class is a word").to_lowercase();
        let is_opened = opened.is_some_and(|names| names.iter().any(|opened| opened == name));
        // A statement about personal data follows the field it is about, not a class.
        let by_field = *name == "personalData" && sees != ["public"];
        if kept_from(&class, sees) && !is_opened && !by_field {
            assert!(
                view.get(name).is_none(),
                "a reader of {sees:?} is shown the envelope's {name}, which is {class}"
            );
        }
    }
    if let Some(data) = view.get("productGroupData") {
        assert_shown(data, &[schema], schema, sees, "productGroupData");
    }
}

/// The JSON view of any document, under the policy of the version it declares.
fn check_json_view(document: &Value, schema: Option<&Schema>, visible: DisclosureSet, sees: Names) {
    if let Some(schema) = schema {
        let view = filter_by_classes(document, &schema.policy, visible).filtered_data;
        assert_view(&view, &schema.root, sees);
    }
}

/// The view of a document that is a passport, under the policy its own fields name.
fn check_typed_view(document: Value, visible: DisclosureSet, sees: Names) {
    let Ok(passport) = serde_json::from_value::<Passport>(document) else {
        return;
    };
    let schema = GROUPS
        .iter()
        .find(|group| group.key == passport.product_group.catalog_key())
        .and_then(|group| group.schemas.get(&passport.schema_version));
    let view = redact_passport(&passport, visible).into_value();
    assert!(view.get("lintResult").is_none(), "a view holds the lints");
    let shown = view.get("productGroupData").and_then(Value::as_object);
    let mut names = shown
        .into_iter()
        .flat_map(serde_json::Map::keys)
        .filter(|name| *name != "productGroup");
    let Some(schema) = schema else {
        assert_eq!(
            names.next(),
            None,
            "a reader of {sees:?} is shown data of a version nobody classified"
        );
        return;
    };
    assert_view(&view, &schema.root, sees);
    // A field this version does not have at the top level is shown only if it has one of that
    // name deeper, and under the strictest class it marks that name with.
    for name in names {
        if schema.root["properties"].get(name).is_some() {
            continue;
        }
        let classes = schema.classes.get(name);
        assert!(
            classes.is_some_and(|found| found.iter().all(|class| !kept_from(class, sees))),
            "a reader of {sees:?} is shown {name}, which the declared version marks {classes:?}"
        );
    }
}

fuzz_target!(|input: Input| {
    LazyLock::force(&SHOWN);
    let group = &GROUPS[usize::from(input.group) % GROUPS.len()];
    let version = group
        .schemas
        .keys()
        .nth(usize::from(input.version) % (group.schemas.len() + 1))
        .map_or(UNKNOWN_VERSION, String::as_str);
    let mut document = if input.typed {
        group.passport.clone()
    } else {
        group.restricted.clone()
    };
    document["schemaVersion"] = json!(version);
    for edit in input.edits.iter().take(16) {
        apply(&mut document, edit, &group.names);
    }
    let (visible, sees) = SETS[usize::from(input.visible) % SETS.len()];
    if input.typed {
        check_typed_view(document, visible, sees);
    } else {
        check_json_view(&document, group.schemas.get(version), visible, sees);
    }
});
