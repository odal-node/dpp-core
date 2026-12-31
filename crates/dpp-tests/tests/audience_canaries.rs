//! Restricted product-group values must not reach public JSON, credential, or AAS views.

use dpp_tests::fixtures::reader_sets;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use dpp_aas::{AssetIdentity, build_aas_from_passport};
use dpp_crypto::keystore::KeyStore;
use dpp_domain::access::{
    DocumentScope, ProductGroupAccessPolicy, filter_by_classes_in_scope, redact_passport,
};
use dpp_domain::compliance::{ComplianceFinding, ComplianceResult};
use dpp_domain::{Disclosure, DisclosureSet, Passport, ProductGroup, ProductGroupCatalog};
use dpp_tests::fixtures::{
    passport_with, schema_compat_fixture, schema_for, with_restricted_envelope_members,
    with_restricted_members,
};
use dpp_vc::sd_jwt_vc::{Issuance, issue, vct_for};
use proptest::prelude::*;
use serde_json::{Map, Number, Value};

const KEY_ID: &str = "issuer";
/// The pattern a document reference's `mediaType` declares. Its marker is a media type of its
/// own; a public one is given a plain `application/pdf`.
const MEDIA_TYPE_PATTERN: &str =
    "^[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}/[A-Za-z0-9][A-Za-z0-9!#$&^_.+-]{0,126}$";
/// The pattern of a digest that a document of a battery states. Its marker is a digest of its own.
const SHA256_PATTERN: &str = "^sha256-[A-Za-z0-9+/]{43}=$";
const ISSUED_AT: i64 = 1_789_000_000;
const PUBLIC_ONLY_GROUPS: &[(&str, &str)] = &[
    (
        "steel",
        "its current product-group policy has no non-public payload fields",
    ),
    (
        "tyre",
        "its current product-group policy has no non-public payload fields",
    ),
    (
        "aluminium",
        "its current product-group policy has no non-public payload fields",
    ),
    (
        "detergent",
        "its current product-group policy has no non-public payload fields",
    ),
];

#[derive(Clone)]
struct Canary {
    path: Vec<String>,
    class: Disclosure,
    values: Vec<Value>,
}

fn versions() -> Vec<(String, String)> {
    ProductGroupCatalog::new()
        .all()
        .iter()
        .map(|descriptor| {
            (
                descriptor.key.clone(),
                descriptor.current_schema_version.clone(),
            )
        })
        .collect()
}

fn public_only_groups() -> Vec<String> {
    versions()
        .into_iter()
        .filter_map(|(key, version)| {
            let policy = ProductGroupAccessPolicy::for_passport(&key, &version)?;
            policy_paths(&policy).is_empty().then_some(key)
        })
        .collect()
}

fn resize_arrays(value: &mut Value, length: usize) {
    match value {
        Value::Array(items) => {
            for item in items.iter_mut() {
                resize_arrays(item, length);
            }
            if let Some(first) = items.first().cloned() {
                items.resize(length, first);
            }
        }
        Value::Object(object) => {
            for item in object.values_mut() {
                resize_arrays(item, length);
            }
        }
        _ => {}
    }
}

fn canary_value(
    value: &Value,
    path: &str,
    next_number: &mut usize,
    array_length: usize,
    values: &mut Vec<Value>,
) -> Value {
    match value {
        Value::String(_) | Value::Null => {
            let marker = Value::String(format!("CANARY-{path}-{}", *next_number));
            *next_number += 1;
            values.push(marker.clone());
            marker
        }
        Value::Number(_) => {
            let sentinel =
                Number::from_f64(424_242.0 + *next_number as f64).expect("finite sentinel");
            *next_number += 1;
            let marker = Value::Number(sentinel);
            values.push(marker.clone());
            marker
        }
        Value::Bool(boolean) => Value::Bool(!*boolean),
        Value::Array(items) => {
            let template = items.first().cloned().unwrap_or(Value::Null);
            Value::Array(
                (0..array_length)
                    .map(|index| {
                        canary_value(
                            &template,
                            &format!("{path}[{index}]"),
                            next_number,
                            array_length,
                            values,
                        )
                    })
                    .collect(),
            )
        }
        Value::Object(object) => {
            let mut canary = Map::new();
            for (key, value) in object {
                canary.insert(
                    key.clone(),
                    canary_value(
                        value,
                        &format!("{path}.{key}"),
                        next_number,
                        array_length,
                        values,
                    ),
                );
            }
            if canary.is_empty() {
                let marker = Value::String(format!("CANARY-{path}-{}", *next_number));
                *next_number += 1;
                values.push(marker.clone());
                canary.insert("canary".to_owned(), marker);
            }
            Value::Object(canary)
        }
    }
}

fn mutate_path(value: &mut Value, path: &[String], mutation: &mut impl FnMut(&mut Value)) -> bool {
    if let Value::Array(items) = value {
        let mut found = false;
        for item in items {
            found |= mutate_path(item, path, mutation);
        }
        return found;
    }
    if path.is_empty() {
        mutation(value);
        return true;
    }
    let Value::Object(object) = value else {
        return false;
    };
    let (head, tail) = path.split_first().expect("non-empty path");
    let Some(child) = object.get_mut(head) else {
        return false;
    };
    if tail.is_empty() {
        mutation(child);
        true
    } else {
        mutate_path(child, tail, mutation)
    }
}

fn remove_path(value: &mut Value, path: &[String]) {
    if let Value::Array(items) = value {
        for item in items {
            remove_path(item, path);
        }
        return;
    }
    let Value::Object(object) = value else {
        return;
    };
    let Some((head, tail)) = path.split_first() else {
        return;
    };
    if tail.is_empty() {
        object.remove(head);
    } else if let Some(child) = object.get_mut(head) {
        remove_path(child, tail);
    }
}

fn policy_paths(policy: &ProductGroupAccessPolicy) -> Vec<(Vec<String>, Disclosure)> {
    let mut paths: Vec<_> = policy
        .field_disclosure
        .iter()
        .filter(|(_, class)| **class != Disclosure::Public)
        .map(|(key, class)| {
            (
                key.split('.').map(str::to_owned).collect::<Vec<_>>(),
                *class,
            )
        })
        .collect();
    paths.sort_by(|left, right| left.0.cmp(&right.0));
    paths
}

fn canaryize_paths(
    value: &mut Value,
    policy: &ProductGroupAccessPolicy,
    paths: &[(Vec<String>, Disclosure)],
    mask: u64,
    array_length: usize,
    include_all: bool,
) -> Vec<Canary> {
    let mut canaries = Vec::new();
    let mut next_number = 0;
    for (index, (path, _)) in paths.iter().enumerate() {
        let included = include_all || index == 0 || mask & (1_u64 << (index % 64)) != 0;
        if !included {
            remove_path(value, path);
            continue;
        }
        let borrowed: Vec<_> = path.iter().map(String::as_str).collect();
        let class = policy.disclosure_for_path(&borrowed, DocumentScope::ProductGroupData);
        if class == Disclosure::Public {
            continue;
        }
        let mut values = Vec::new();
        let found = mutate_path(value, path, &mut |field| {
            *field = canary_value(
                field,
                &path.join("."),
                &mut next_number,
                array_length,
                &mut values,
            );
        });
        if found {
            canaries.push(Canary {
                path: path.clone(),
                class,
                values,
            });
        }
    }
    canaries
}

fn payload_with_canaries(
    key: &str,
    version: &str,
    policy: &ProductGroupAccessPolicy,
    mask: u64,
    array_length: usize,
    include_all: bool,
) -> (Value, Vec<Canary>) {
    let schema = schema_for(key, version);
    let data = with_restricted_members(schema_compat_fixture(key, version), &schema, policy, true);
    let mut data = data;
    resize_arrays(&mut data, array_length);
    let canaries = canaryize_paths(
        &mut data,
        policy,
        &policy_paths(policy),
        mask,
        array_length,
        include_all,
    );
    (data, canaries)
}

fn canaryize_envelope(passport: &mut Value, policy: &ProductGroupAccessPolicy) -> Vec<Canary> {
    let mut fields: Vec<_> = policy
        .envelope_disclosure
        .iter()
        .filter(|(key, class)| {
            **class != Disclosure::Public && !policy.public_envelope_fields.contains(*key)
        })
        .map(|(key, class)| (key.clone(), *class))
        .collect();
    fields.sort_by(|left, right| left.0.cmp(&right.0));

    let mut canaries = Vec::new();
    let mut next_number = 10_000;
    for (key, _) in fields {
        let path = vec![key.clone()];
        let class = policy.disclosure_for_path(&[&key], DocumentScope::Envelope);
        let mut values = Vec::new();
        let found = mutate_path(passport, &path, &mut |field| {
            *field = canary_value(field, &key, &mut next_number, 1, &mut values);
        });
        if found && class != Disclosure::Public {
            canaries.push(Canary {
                path,
                class,
                values,
            });
        }
    }
    canaries
}

fn values_at_path<'a>(value: &'a Value, path: &[String], found: &mut Vec<&'a Value>) {
    if let Value::Array(items) = value {
        for item in items {
            values_at_path(item, path, found);
        }
        return;
    }
    if path.is_empty() {
        found.push(value);
        return;
    }
    if let Value::Object(object) = value
        && let Some(child) = object.get(&path[0])
    {
        values_at_path(child, &path[1..], found);
    }
}

fn contains_value(tree: &Value, needle: &Value) -> bool {
    if tree == needle {
        return true;
    }
    match tree {
        Value::Array(items) => items.iter().any(|item| contains_value(item, needle)),
        Value::Object(object) => object.values().any(|item| contains_value(item, needle)),
        _ => false,
    }
}

/// What some reader of this product group sees who may see `canary`.
fn a_reader_of(policy: &ProductGroupAccessPolicy, canary: &Canary) -> DisclosureSet {
    assert_ne!(canary.class, Disclosure::Public, "no canary is public");
    reader_sets(&ProductGroup::from_wire_tag(&policy.product_group))
        .into_iter()
        .find(|classes| {
            (1..=canary.path.len()).all(|depth| {
                let borrowed: Vec<_> = canary.path[..depth].iter().map(String::as_str).collect();
                classes.contains(
                    policy.disclosure_for_path(&borrowed, DocumentScope::ProductGroupData),
                )
            })
        })
        .unwrap_or_else(|| panic!("nobody reads {:?}", canary.path))
}

fn assert_no_canaries(value: &Value, canaries: &[Canary], context: &str) {
    for canary in canaries {
        let mut found = Vec::new();
        values_at_path(value, &canary.path, &mut found);
        assert!(
            found.is_empty(),
            "{context}: restricted path {:?} remained visible",
            canary.path
        );
        for marker in &canary.values {
            assert!(
                !contains_value(value, marker),
                "{context}: restricted marker {marker} remained visible"
            );
        }
    }
}

fn assert_canaries_visible(
    value: &Value,
    policy: &ProductGroupAccessPolicy,
    canaries: &[Canary],
    context: &str,
) {
    for canary in canaries {
        let classes = a_reader_of(policy, canary);
        let decision =
            filter_by_classes_in_scope(value, policy, classes, DocumentScope::ProductGroupData);
        let mut found = Vec::new();
        values_at_path(&decision.filtered_data, &canary.path, &mut found);
        assert!(
            !found.is_empty(),
            "{context}: positive control hid {:?} from {classes:?}",
            canary.path
        );
        for marker in &canary.values {
            assert!(
                contains_value(&decision.filtered_data, marker),
                "{context}: positive control lost {marker} from {:?}",
                canary.path
            );
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_product_group_views_drop_restricted_canaries(
        mask in any::<u64>(),
        array_length in 1usize..=3,
    ) {
        for (key, version) in versions() {
            let policy = ProductGroupAccessPolicy::for_passport(&key, &version)
                .expect("the current group schema has an access policy");
            let (data, canaries) = payload_with_canaries(
                &key,
                &version,
                &policy,
                mask,
                array_length,
                false,
            );
            if canaries.is_empty() {
                prop_assert!(
                    policy_paths(&policy).is_empty(),
                    "{key} {version} has policy paths but no injectable canaries"
                );
                continue;
            }
            let public = filter_by_classes_in_scope(
                &data,
                &policy,
                DisclosureSet::PUBLIC,
                DocumentScope::ProductGroupData,
            );
            assert_no_canaries(
                &public.filtered_data,
                &canaries,
                &format!("{key} {version} JSON filter"),
            );
            assert_canaries_visible(
                &data,
                &policy,
                &canaries,
                &format!("{key} {version} JSON filter"),
            );
        }
    }
}

#[test]
fn public_only_groups_are_documented() {
    let actual = public_only_groups();
    let documented: Vec<_> = PUBLIC_ONLY_GROUPS
        .iter()
        .map(|(key, _)| (*key).to_owned())
        .collect();
    assert_eq!(
        actual, documented,
        "each group without restricted payload fields needs a reason"
    );
}

fn key_store() -> (KeyStore, std::path::PathBuf) {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("audience-canaries-{}.json", uuid::Uuid::now_v7()));
    let store = KeyStore::create(&path, &uuid::Uuid::now_v7().to_string())
        .expect("create issuer key store");
    store.generate_key(KEY_ID).expect("generate issuer key");
    (store, path)
}

fn signed_payload(jwt: &str) -> Value {
    let payload = jwt.split('.').nth(1).expect("JWT payload segment");
    serde_json::from_slice(&B64.decode(payload).expect("base64url payload")).expect("JSON payload")
}

#[test]
fn sd_jwt_views_do_not_contain_restricted_canaries() {
    let (store, path) = key_store();
    for (key, version) in versions() {
        let group = ProductGroup::from_wire_tag(&key);
        let policy = ProductGroupAccessPolicy::for_passport(&key, &version)
            .expect("the current group schema has an access policy");
        let (data, mut canaries) =
            payload_with_canaries(&key, &version, &policy, u64::MAX, 1, true);
        let mut passport = passport_with(&group, &version, data);
        with_restricted_envelope_members(&mut passport, &policy, true);
        canaries.extend(canaryize_envelope(&mut passport, &policy));

        let vct = vct_for(group, &version);
        let credential = issue(
            &store,
            KEY_ID,
            &passport,
            &policy,
            &Issuance {
                issuer: "https://issuer.example",
                vct: &vct,
                issued_at: ISSUED_AT,
                expires_at: Some(ISSUED_AT + 31_536_000),
                not_before: None,
                holder_key: None,
                status: None,
            },
        )
        .unwrap_or_else(|error| panic!("issuing {key} {version}: {error:?}"));

        let signed = signed_payload(credential.jwt());
        assert_no_canaries(&signed, &canaries, &format!("{key} {version} signed JWT"));
        let presented = credential
            .present(&[])
            .unwrap_or_else(|error| panic!("presenting {key} {version}: {error:?}"));
        let disclosed = Value::Object(
            presented
                .disclosed_payload()
                .unwrap_or_else(|error| panic!("decoding {key} {version}: {error:?}")),
        );
        assert_no_canaries(
            &disclosed,
            &canaries,
            &format!("{key} {version} empty presentation"),
        );
    }
    let _ = std::fs::remove_file(path);
}

/// `node`, or the definition its local `$ref` names.
fn resolve<'a>(schema: &'a Value, node: &'a Value) -> &'a Value {
    node.get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix('#'))
        .and_then(|pointer| schema.pointer(pointer))
        .unwrap_or(node)
}

/// The first JSON type `node` allows other than `null`.
fn schema_type(node: &Value) -> Option<&str> {
    match node.get("type") {
        Some(Value::String(kind)) => Some(kind.as_str()),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .filter_map(Value::as_str)
            .find(|kind| *kind != "null"),
        _ if node.get("properties").is_some() => Some("object"),
        _ if node.get("items").is_some() => Some("array"),
        _ => None,
    }
}

/// A value the schema `node` allows, with a unique marker in every leaf `policy` classes
/// above public that can hold one: free text, a URL, a number, an integer. Every other
/// leaf gets a plain value its type and pattern allow, an enumeration its first value, a
/// choice its first branch. An optional member is left out unless it carries a marker.
/// Each marker planted is added to `planted`.
fn schema_instance(
    schema: &Value,
    node: &Value,
    path: &mut Vec<String>,
    policy: &ProductGroupAccessPolicy,
    next: &mut usize,
    planted: &mut Vec<Canary>,
) -> Value {
    let node = resolve(schema, node);
    if let Some(first) = node
        .get("oneOf")
        .or_else(|| node.get("anyOf"))
        .and_then(Value::as_array)
        .and_then(|branches| branches.first())
    {
        return schema_instance(schema, first, path, policy, next, planted);
    }
    if let Some(value) = node.get("const") {
        return value.clone();
    }
    if let Some(Value::Array(options)) = node.get("enum") {
        return options
            .iter()
            .find(|option| !option.is_null())
            .cloned()
            .unwrap_or(Value::Null);
    }
    let borrowed: Vec<&str> = path.iter().map(String::as_str).collect();
    let class = policy.disclosure_for_path(&borrowed, DocumentScope::ProductGroupData);
    // A language map is a leaf: an object from a language tag to a text, whose marker is the
    // text of its one entry, so a leak of that leaf alone is caught.
    if node.get("x-multilingual") == Some(&Value::Bool(true)) {
        let text = format!("CANARY-{}-{}", path.join("."), *next);
        let entry = |text: String| {
            let mut map = Map::new();
            map.insert("en-IE".to_owned(), Value::String(text));
            Value::Object(map)
        };
        if class == Disclosure::Public {
            return entry("public".to_owned());
        }
        *next += 1;
        planted.push(Canary {
            path: path.clone(),
            class,
            values: vec![Value::String(text.clone())],
        });
        return entry(text);
    }
    let format = node.get("format").and_then(Value::as_str);
    let pattern = node.get("pattern").and_then(Value::as_str);
    let url = format == Some("uri") || pattern == Some("^https?://.+");
    // Some timestamps are typed only in their description; the typed model parses them.
    let timestamp = format.is_none()
        && pattern.is_none()
        && node
            .get("description")
            .and_then(Value::as_str)
            .is_some_and(|text| text.contains("ISO 8601"));
    let marker =
        match schema_type(node) {
            Some("string") if timestamp => Some(Value::String(format!(
                "2099-12-31T{:02}:{:02}:{:02}Z",
                *next / 3600 % 24,
                *next / 60 % 60,
                *next % 60
            ))),
            // A media type is a bare `type/subtype`, so its marker is one: valid under the
            // pattern, unique by its counter, and so a leak of that leaf alone is caught.
            Some("string") if pattern == Some(MEDIA_TYPE_PATTERN) => {
                Some(Value::String(format!("application/x-canary-{}", *next)))
            }
            Some("string") if pattern == Some(SHA256_PATTERN) => {
                Some(Value::String(format!("sha256-{:0>42}A=", *next)))
            }
            Some("string") if format.is_none() && pattern.is_none() => Some(Value::String(
                format!("CANARY-{}-{}", path.join("."), *next),
            )),
            Some("string") if url => Some(Value::String(format!(
                "https://canary.example/{}-{}",
                path.join("."),
                *next
            ))),
            Some("number") => Number::from_f64(424_242.25 + *next as f64).map(Value::Number),
            Some("integer") => Some(Value::Number(Number::from(424_242_u64 + *next as u64))),
            _ => None,
        };
    if class != Disclosure::Public
        && let Some(marker) = marker
    {
        *next += 1;
        planted.push(Canary {
            path: path.clone(),
            class,
            values: vec![marker.clone()],
        });
        return marker;
    }
    match schema_type(node) {
        Some("object") => {
            let required: Vec<&str> = node
                .get("required")
                .and_then(Value::as_array)
                .map(|names| names.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut object = Map::new();
            if let Some(Value::Object(properties)) = node.get("properties") {
                for (name, member) in properties {
                    let before = planted.len();
                    path.push(name.clone());
                    let value = schema_instance(schema, member, path, policy, next, planted);
                    path.pop();
                    if planted.len() > before || required.contains(&name.as_str()) {
                        object.insert(name.clone(), value);
                    }
                }
            }
            Value::Object(object)
        }
        Some("array") => {
            let items = node.get("items").unwrap_or(&Value::Null);
            Value::Array(vec![schema_instance(
                schema, items, path, policy, next, planted,
            )])
        }
        Some("string") => Value::String(
            match (format, pattern) {
                (Some("date"), _) | (_, Some("^[0-9]{4}-[0-9]{2}-[0-9]{2}$")) => "2026-01-01",
                (Some("date-time"), _) => "2026-01-01T00:00:00Z",
                _ if timestamp => "2026-01-01T00:00:00Z",
                _ if url => "https://example.com/",
                (_, Some("^[0-9]{14}$")) => "09506000134352",
                (_, Some(media_type)) if media_type == MEDIA_TYPE_PATTERN => "application/pdf",
                (_, Some("^[A-Z]{2}$")) => "DE",
                (_, Some(did)) if did.starts_with("^did:") => "did:web:example.com",
                _ => "public",
            }
            .to_owned(),
        ),
        Some("number" | "integer") => Value::Number(Number::from(1)),
        Some("boolean") => Value::Bool(true),
        _ => Value::Null,
    }
}

/// The group's fixture with a canary in every restricted leaf its typed model holds, the
/// canaries planted, and the restricted leaves that could not carry one.
///
/// [`with_restricted_members`] writes the string `"restricted"` whatever a field's type,
/// which a typed `Passport` does not deserialise, so each restricted top-level property is
/// built from the schema instead. A property is kept only if the passport still
/// deserialises, and a canary only if a reader allowed to see its field sees it in the
/// typed view: a value the typed model drops is never counted as tested.
fn typed_payload_with_canaries(
    key: &str,
    version: &str,
    policy: &ProductGroupAccessPolicy,
) -> (Value, Vec<Canary>, Vec<String>) {
    let group = ProductGroup::from_wire_tag(key);
    let schema = schema_for(key, version);
    let mut data = schema_compat_fixture(key, version);
    let restricted: Vec<String> = policy_paths(policy)
        .into_iter()
        .map(|(path, _)| path[0].clone())
        .collect();
    let mut canaries = Vec::new();
    let mut unfitted = Vec::new();
    let mut next = 0;
    let root = resolve(&schema, &schema);
    let Some(Value::Object(properties)) = root.get("properties") else {
        return (data, canaries, unfitted);
    };
    for (name, member) in properties {
        if !restricted.contains(name) {
            continue;
        }
        let mut planted = Vec::new();
        let value = schema_instance(
            &schema,
            member,
            &mut vec![name.clone()],
            policy,
            &mut next,
            &mut planted,
        );
        if planted.is_empty() {
            unfitted.push(format!("{name} (no leaf can hold a marker)"));
            continue;
        }
        let mut trial = data.clone();
        trial[name.as_str()] = value;
        let raw = passport_with(&group, version, trial.clone());
        let passport = match serde_json::from_value::<Passport>(raw) {
            Ok(passport) => passport,
            Err(error) => {
                unfitted.push(format!("{name} (does not deserialise: {error})"));
                continue;
            }
        };
        let (visible, dropped): (Vec<_>, Vec<_>) = planted.into_iter().partition(|canary| {
            let classes = a_reader_of(policy, canary);
            contains_value(
                &redact_passport(&passport, classes).into_value(),
                &canary.values[0],
            )
        });
        unfitted.extend(
            dropped
                .iter()
                .map(|canary| format!("{} (dropped by the typed model)", canary.path.join("."))),
        );
        data = trial;
        canaries.extend(visible);
    }
    (data, canaries, unfitted)
}

/// Restricted fields whose typed form cannot hold a unique marker, so the typed views are
/// not checked for them. The JSON filter and SD-JWT properties above still cover them.
const TYPED_UNMARKABLE: &[(&str, &str, &str)] = &[
    ("battery", "batteryStatus", "an enumeration"),
    ("battery", "dueDiligenceOperatorScope", "an enumeration"),
    ("textile", "sparePartsAvailable", "a boolean"),
];

#[test]
fn typed_public_views_drop_restricted_canaries() {
    let public_only = public_only_groups();
    let mut unmarkable = Vec::new();
    for (key, version) in versions() {
        let group = ProductGroup::from_wire_tag(&key);
        let policy = ProductGroupAccessPolicy::for_passport(&key, &version)
            .expect("the current group schema has an access policy");
        let (data, canaries, unfitted) = typed_payload_with_canaries(&key, &version, &policy);
        unmarkable.extend(unfitted.into_iter().map(|field| format!("{key}: {field}")));
        assert_eq!(
            canaries.is_empty(),
            public_only.contains(&key),
            "{key} {version}: a group with restricted fields must carry typed canaries"
        );
        if canaries.is_empty() {
            continue;
        }

        let raw = passport_with(&group, &version, data);
        let passport = serde_json::from_value::<Passport>(raw)
            .unwrap_or_else(|error| panic!("{key} {version}: canary passport: {error}"));
        let public = redact_passport(&passport, DisclosureSet::PUBLIC).into_value();
        let context = format!("{key} {version} redacted passport");
        assert_no_canaries(&public, &canaries, &context);
        if let Some(public_data) = public.get("productGroupData") {
            assert_no_canaries(public_data, &canaries, &context);
        }

        let identity = AssetIdentity::from_passport(&passport)
            .unwrap_or_else(|| panic!("{key} {version}: passport has no AAS identity"));
        let (shell, submodels) =
            build_aas_from_passport(&passport, identity, DisclosureSet::PUBLIC)
                .unwrap_or_else(|error| panic!("{key} {version}: building AAS: {error:?}"));
        let aas = serde_json::to_value((shell, submodels)).expect("AAS serializes");
        assert_no_canaries(&aas, &canaries, &format!("{key} {version} AAS"));
    }
    let expected: Vec<String> = TYPED_UNMARKABLE
        .iter()
        .map(|(key, field, _)| format!("{key}: {field} (no leaf can hold a marker)"))
        .collect();
    unmarkable.sort();
    assert_eq!(
        unmarkable, expected,
        "restricted fields the typed views cannot check have changed; update TYPED_UNMARKABLE"
    );
}

/// The compliance determination is public, and was made over the hidden fields too. Its hash over
/// the product data would confirm a guess about one of them, and a note about one says what it
/// holds. Every way out of a passport is checked, for every group that hides something.
#[test]
fn a_determination_gives_away_no_hidden_field() {
    let (store, path) = key_store();
    for (key, version) in versions() {
        let group = ProductGroup::from_wire_tag(&key);
        let policy = ProductGroupAccessPolicy::for_passport(&key, &version)
            .expect("the current group schema has an access policy");
        let (data, canaries, _) = typed_payload_with_canaries(&key, &version, &policy);
        if canaries.is_empty() {
            continue;
        }
        let mut passport: Passport =
            serde_json::from_value(passport_with(&group, &version, data)).expect("a passport");
        let note = |canary: &Canary| {
            let field = format!("/{}", canary.path.join("/"));
            ComplianceFinding::new(
                "test.note",
                field,
                format!("NOTE-{}", canary.path.join(".")),
            )
        };
        let determination = ComplianceResult {
            warnings: canaries.iter().map(note).collect(),
            ..ComplianceResult::passthrough()
        };
        passport
            .attach_compliance_result(determination)
            .expect("a bound determination");
        let full = serde_json::to_value(&passport).expect("JSON");
        let hash = full["complianceResult"]["inputHash"]
            .as_str()
            .expect("a hash");
        assert!(full.to_string().contains("NOTE-"), "the premise");

        let identity = AssetIdentity::from_passport(&passport).expect("an AAS identity");
        let aas =
            build_aas_from_passport(&passport, identity, DisclosureSet::PUBLIC).expect("an AAS");
        let vct = vct_for(group, &version);
        let issuance = Issuance {
            issuer: "https://issuer.example",
            vct: &vct,
            issued_at: ISSUED_AT,
            expires_at: Some(ISSUED_AT + 31_536_000),
            not_before: None,
            holder_key: None,
            status: None,
        };
        let credential = issue(&store, KEY_ID, &full, &policy, &issuance).expect("a credential");
        // Every disclosure shown: neither may be in the credential at all.
        let shown = credential.disclosed_payload().expect("a payload");
        for (way, text) in [
            (
                "public view",
                redact_passport(&passport, DisclosureSet::PUBLIC)
                    .into_value()
                    .to_string(),
            ),
            ("AAS", serde_json::to_string(&aas).expect("JSON")),
            ("credential", Value::Object(shown).to_string()),
        ] {
            assert!(
                !text.contains(hash),
                "{key} {version}: the hash is in the {way}"
            );
            assert!(
                !text.contains("NOTE-"),
                "{key} {version}: a note is in the {way}"
            );
        }
        for classes in reader_sets(&passport.product_group) {
            let view = redact_passport(&passport, classes).into_value().to_string();
            assert!(
                !view.contains(hash),
                "{key} {version}: {classes:?} gets the hash"
            );
        }
    }
    let _ = std::fs::remove_file(path);
}
