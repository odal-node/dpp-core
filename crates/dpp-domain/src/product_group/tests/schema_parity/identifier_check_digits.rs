//! Every current schema path carrying a GS1 identifier keeps the schema/read/write
//! boundary in parity, including paths reached through local `$ref`s.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;

use serde_json::Value;

use crate::catalog::ProductGroupCatalog;
use crate::identifier::{ActorIdentifier, Gln, GlnAi};
use crate::passport::Passport;
use crate::product_group::{ProductGroup, ProductGroupData};
use crate::schemas::{LensRegistry, VersionedSchemaRegistry};
use crate::status::PassportStatus;

use super::samples::fully_populated_samples;

const MAX_REF_HOPS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum IdentifierKind {
    Gln,
    Gtin,
}

impl IdentifierKind {
    fn value_member(self) -> &'static str {
        match self {
            Self::Gln => "gln",
            Self::Gtin => "gtin",
        }
    }

    fn digits(self) -> usize {
        match self {
            Self::Gln => 13,
            Self::Gtin => 14,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct IdentifierPath {
    path: Vec<String>,
    kind: IdentifierKind,
}

fn resolve_schema<'a>(root: &'a Value, mut node: &'a Value) -> &'a Value {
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
    }));

    if let Some(properties) = node.get("properties").and_then(Value::as_object) {
        for (name, property) in properties {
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

fn schema_identifier_paths(schema: &Value) -> Vec<IdentifierPath> {
    let mut paths = BTreeSet::new();
    walk_schema(schema, schema, &mut Vec::new(), &mut Vec::new(), &mut paths);
    paths.into_iter().collect()
}

fn value_at_path<'a>(mut value: &'a Value, path: &[String]) -> &'a Value {
    for segment in path {
        value = value
            .get(segment)
            .unwrap_or_else(|| panic!("missing data at {}", path.join("/")));
    }
    value
}

fn value_at_path_mut<'a>(mut value: &'a mut Value, path: &[String]) -> &'a mut Value {
    for segment in path {
        value = value
            .get_mut(segment)
            .unwrap_or_else(|| panic!("missing mutable data at {}", path.join("/")));
    }
    value
}

fn wrong_check_digit(value: &str) -> String {
    let (body, last) = value.split_at(value.len() - 1);
    let replacement = if last == "0" { "1" } else { "0" };
    format!("{body}{replacement}")
}

fn set_wrong_check_digit(value: &mut Value, path: &[String], kind: IdentifierKind) {
    let identifier = value_at_path_mut(value, path);
    let member = identifier
        .get(kind.value_member())
        .and_then(Value::as_str)
        .expect("schema-discovered identifier path has its GS1 value");
    let wrong = wrong_check_digit(member);
    identifier[kind.value_member()] = Value::String(wrong);
}

fn product_group_payload(value: &Value) -> Value {
    let mut payload = value.clone();
    payload
        .as_object_mut()
        .expect("product-group payload is an object")
        .remove("productGroup");
    payload
}

fn passport_for_sample(sample: ProductGroupData, schema_version: &str) -> Passport {
    let mut passport = crate::test_support::sample_passport();
    passport.product_group = sample.product_group();
    passport.product_group_data = Some(sample);
    passport.schema_version = schema_version.to_owned();
    passport
}

fn collect_envelope_actor_paths(
    value: &Value,
    path: &mut Vec<String>,
    found: &mut Vec<Vec<String>>,
) {
    if value.get("scheme").and_then(Value::as_str) == Some("gs1")
        && value.get("gln").and_then(Value::as_str).is_some()
    {
        found.push(path.clone());
        return;
    }
    if let Some(object) = value.as_object() {
        for (key, member) in object {
            path.push(key.clone());
            collect_envelope_actor_paths(member, path, found);
            path.pop();
        }
    }
}

fn valid_actor_identifier(ai: GlnAi) -> ActorIdentifier {
    ActorIdentifier::gs1(ai, Gln::parse("4012345000009").expect("valid GLN fixture"))
}

#[test]
fn current_schema_check_digit_paths_agree_with_stored_read_and_publish_gate() {
    let schemas = VersionedSchemaRegistry::new();
    let catalog = ProductGroupCatalog::new();
    let lenses = LensRegistry::new();
    let samples = fully_populated_samples();
    let sampled_groups: BTreeSet<String> = samples
        .iter()
        .map(|sample| sample.product_group().catalog_key().to_owned())
        .collect();
    assert_eq!(
        sampled_groups,
        schemas
            .product_groups()
            .into_iter()
            .map(str::to_owned)
            .collect(),
        "every current schema needs a data sample so discovered paths are exercised"
    );

    let mut schema_path_count = 0;
    for sample in samples {
        let product_group = sample.product_group();
        let key = product_group.catalog_key();
        let version = catalog
            .current_schema_version(key)
            .expect("catalog product groups have a current schema");
        let schema_json = schemas
            .get(key, &version.parse().expect("catalog version is semver"))
            .expect("catalog current version is embedded");
        let schema: Value = serde_json::from_str(schema_json).expect("embedded schema is JSON");
        let paths = schema_identifier_paths(&schema);
        assert!(
            !paths.is_empty(),
            "{key} v{version}: no check-digit path was discovered from its schema"
        );

        let original = serde_json::to_value(&sample).expect("sample serialises");
        let original_schema_payload = product_group_payload(&original);
        schemas
            .validate_strict(key, version, &original_schema_payload)
            .unwrap_or_else(|error| panic!("{key} v{version}: valid fixture rejected: {error:?}"));
        let passport = passport_for_sample(sample, version);
        let original_document = serde_json::to_value(&passport).expect("passport serialises");
        let read = Passport::from_stored(original_document.clone(), &lenses, &catalog)
            .unwrap_or_else(|error| {
                panic!("{key} v{version}: valid stored payload rejected: {error}")
            });
        assert_eq!(
            serde_json::to_value(read).expect("valid passport serialises back"),
            original_document,
            "{key} v{version}: valid read must preserve the document"
        );

        for identifier_path in paths {
            schema_path_count += 1;
            let member = value_at_path(&original, &identifier_path.path)
                .get(identifier_path.kind.value_member())
                .and_then(Value::as_str)
                .unwrap_or_else(|| {
                    panic!(
                        "{key} v{version}: discovered {:?} path {} has no value",
                        identifier_path.kind,
                        identifier_path.path.join("/")
                    )
                });
            assert_eq!(member.len(), identifier_path.kind.digits());

            let mut wrong_document = original_document.clone();
            let mut full_path = vec!["productGroupData".to_owned()];
            full_path.extend(identifier_path.path.iter().cloned());
            set_wrong_check_digit(&mut wrong_document, &full_path, identifier_path.kind);
            let wrong_schema_payload = product_group_payload(&wrong_document["productGroupData"]);
            schemas
                .validate_strict(key, version, &wrong_schema_payload)
                .unwrap_or_else(|error| {
                    panic!(
                        "{key} v{version}: schema rejected wrong {:?} at {}: {error:?}",
                        identifier_path.kind,
                        identifier_path.path.join("/")
                    )
                });

            let mut wrong_read = Passport::from_stored(wrong_document.clone(), &lenses, &catalog)
                .unwrap_or_else(|error| {
                    panic!(
                        "{key} v{version}: stored read rejected wrong {:?} at {}: {error}",
                        identifier_path.kind,
                        identifier_path.path.join("/")
                    )
                });
            assert_eq!(
                serde_json::to_value(&wrong_read).expect("wrong-digit passport serialises"),
                wrong_document,
                "{key} v{version}: stored read must preserve a wrong check digit"
            );

            match identifier_path.kind {
                IdentifierKind::Gtin => {
                    assert!(
                        matches!(
                            wrong_read.product_group_data.as_ref(),
                            Some(ProductGroupData::Unread { .. })
                        ),
                        "{key}: a wrong GTIN remains unread typed data"
                    );
                    assert!(
                        crate::product::ProductIdentity::from_passport(&wrong_read).is_none(),
                        "an unread GTIN must never become an identity key"
                    );
                }
                IdentifierKind::Gln => {
                    let Some(ProductGroupData::Battery(battery)) =
                        wrong_read.product_group_data.as_ref()
                    else {
                        panic!("{key}: wrong GLN should not make otherwise readable data unread")
                    };
                    assert!(matches!(
                        battery
                            .carbon_footprint_declaration
                            .as_ref()
                            .and_then(|declaration| declaration
                                .manufacturing_plant_identifier
                                .as_ref()),
                        Some(ActorIdentifier::Gs1Unverified(_))
                    ));
                }
            }

            let refusal = wrong_read
                .transition_to(PassportStatus::Published)
                .expect_err("the first-publish gate refuses the wrong check digit");
            let message = refusal.to_string();
            match identifier_path.kind {
                IdentifierKind::Gtin => assert!(
                    message.contains("not evaluated"),
                    "{key}: an unread payload cannot get a passing verdict: {message}"
                ),
                IdentifierKind::Gln => assert!(
                    message.contains(
                        "/productGroupData/carbonFootprintDeclaration/manufacturingPlantIdentifier"
                    ),
                    "{key}: the GLN write gate names the field: {message}"
                ),
            }
        }
    }

    let mut envelope = crate::test_support::fully_populated_passport();
    let textile = fully_populated_samples()
        .into_iter()
        .find(|sample| sample.product_group() == ProductGroup::Textile)
        .expect("schema-parity fixture includes textile");
    envelope.product_group = ProductGroup::Textile;
    envelope.product_group_data = Some(textile);
    envelope.schema_version = catalog
        .current_schema_version("textile")
        .expect("textile schema version")
        .to_owned();
    envelope.status = PassportStatus::Draft;
    envelope.published_at = None;
    envelope.retention_locked = false;

    let party = valid_actor_identifier(GlnAi::Party);
    envelope.manufacturer.identifier = Some(party.clone());
    envelope
        .responsible_operator
        .as_mut()
        .expect("fully populated passport has an operator")
        .operator
        .identifier = Some(party);
    envelope
        .facility
        .as_mut()
        .expect("fully populated passport has a facility")
        .identifier = Some(valid_actor_identifier(GlnAi::Location));

    let envelope_document = serde_json::to_value(&envelope).expect("envelope serialises");
    let mut envelope_only = envelope_document.clone();
    envelope_only
        .as_object_mut()
        .expect("passport serialises as an object")
        .remove("productGroupData");
    let mut envelope_paths = Vec::new();
    collect_envelope_actor_paths(&envelope_only, &mut Vec::new(), &mut envelope_paths);
    assert_eq!(
        envelope_paths.len(),
        3,
        "every envelope ActorIdentifier fixture must be driven"
    );
    let valid_envelope = Passport::from_stored(envelope_document.clone(), &lenses, &catalog)
        .expect("valid envelope identifiers read");
    assert_eq!(
        serde_json::to_value(valid_envelope).expect("envelope read serialises back"),
        envelope_document
    );

    for path in &envelope_paths {
        let mut wrong_document = envelope_document.clone();
        set_wrong_check_digit(&mut wrong_document, path, IdentifierKind::Gln);
        let mut wrong_read = Passport::from_stored(wrong_document.clone(), &lenses, &catalog)
            .unwrap_or_else(|error| {
                panic!("envelope {} was refused on read: {error}", path.join("/"))
            });
        assert_eq!(
            serde_json::to_value(&wrong_read).expect("wrong envelope GLN serialises back"),
            wrong_document,
            "envelope path {} must round-trip",
            path.join("/")
        );
        let refusal = wrong_read
            .transition_to(PassportStatus::Published)
            .expect_err("the envelope GLN is refused at first publish");
        assert!(
            refusal
                .to_string()
                .contains(&format!("/{}", path.join("/"))),
            "{}: {refusal}",
            path.join("/")
        );
    }

    eprintln!(
        "checked {schema_path_count} schema identifier paths and {} envelope ActorIdentifier paths",
        envelope_paths.len()
    );
}
