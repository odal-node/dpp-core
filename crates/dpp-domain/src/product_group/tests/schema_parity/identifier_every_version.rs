//! Every shipped schema version's GS1 identifier paths, judged by the version's schema, by a stored
//! read, and by the publish gate.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;

use serde_json::Value;

use crate::error::dpp::DppError;
use crate::identifier::ActorIdentifier;
use crate::schemas::VersionedSchemaRegistry;

use super::identifier_paths::{
    IdentifierKind, IdentifierPath, resolve_schema, schema_identifier_paths, wrong_check_digit,
};
use super::shipped::{
    NOT_TYPED_READABLE, PathPart, frozen_document, is_typed, item_schema, minimal_value,
    property_schema, schema_of, shipped_versions, stored_read, stored_read_accepts, with_leaf,
};

/// Valid check digits: a GTIN and a GLN that `Gtin::parse` and `Gln::parse` accept.
const VALID_GTIN: &str = "09506000134352";
const VALID_GLN: &str = "4012345000009";

/// Identifier paths whose materialised base the version's schema refuses, so no check is made on
/// them: `(group, version, path, reason)`. Asserted exactly in both directions.
const IDENTIFIER_UNFIXTURABLE: &[(&str, &str, &str, &str)] = &[];

/// The alternative of `node` that names the GS1 scheme, found through `oneOf`, `anyOf` and `allOf`.
fn gs1_alternative<'a>(root: &'a Value, node: &'a Value) -> Option<&'a Value> {
    let node = resolve_schema(root, node);
    let scheme = node
        .get("properties")
        .and_then(|properties| properties.get("scheme"))
        .map(|scheme| resolve_schema(root, scheme));
    if scheme.and_then(|scheme| scheme.get("const")) == Some(&Value::String("gs1".into())) {
        return Some(node);
    }
    for keyword in ["oneOf", "anyOf", "allOf"] {
        for alternative in node
            .get(keyword)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(found) = gs1_alternative(root, alternative) {
                return Some(found);
            }
        }
    }
    None
}

/// The identifier at `identifier`'s path, with `value` as its digits: the bare string, or the GS1
/// object the path's schema node declares, at its minimal value with `value` in its digit member.
fn identifier_leaf(schema: &Value, identifier: &IdentifierPath, value: &str) -> Value {
    if identifier.bare {
        return Value::String(value.to_owned());
    }
    let mut node = schema;
    for part in identifier.parts() {
        node = match part {
            PathPart::Property(name) => property_schema(schema, node, &name).unwrap_or_else(|| {
                panic!("{}: the schema declares no `{name}`", identifier.dotted())
            }),
            PathPart::Item(index) => item_schema(node, index),
        };
    }
    let alternative = gs1_alternative(schema, node)
        .unwrap_or_else(|| panic!("{}: no GS1 alternative", identifier.dotted()));
    let mut leaf = minimal_value(alternative, schema);
    leaf[identifier.kind.value_member()] = Value::String(value.to_owned());
    leaf
}

/// The messages the publish gate gives at `field`. A failure that is not a field error panics.
fn errors_at(result: &Result<(), DppError>, field: &str) -> Vec<String> {
    match result {
        Ok(()) => Vec::new(),
        Err(DppError::Validation(errors)) => errors
            .errors
            .iter()
            .filter(|error| error.field == field)
            .map(|error| error.message.clone())
            .collect(),
        Err(other) => panic!("the publish gate returned a non-field error: {other}"),
    }
}

/// Every shipped `(group, version)` and every GS1 identifier path its schema declares.
///
/// A valid identifier is written at the path, and a copy carries a wrong check digit. The schema
/// accepts both, since no pattern can test a check digit. The stored read keeps the valid one typed,
/// and reads the wrong one as `Unread` for a product identifier or as an unverified actor identifier
/// for a GLN. The publish gate refuses the wrong one at that identifier's field and not the valid one.
///
/// A path whose base the schema refuses is listed in `IDENTIFIER_UNFIXTURABLE`, and a version no
/// stored read returns typed is listed in `NOT_TYPED_READABLE` and gets only the schema check. Both
/// tables are asserted exactly.
#[test]
fn every_shipped_version_checks_check_digits_at_schema_read_and_gate() {
    let registry = VersionedSchemaRegistry::new();
    let mut unfixturable: BTreeSet<(String, String, String)> = BTreeSet::new();
    let mut untyped: BTreeSet<(String, String)> = BTreeSet::new();
    let (mut versions_checked, mut paths_checked) = (0usize, 0usize);

    for (group, version) in shipped_versions(&registry) {
        let version_text = version.to_string();
        let schema = schema_of(&registry, &group, &version);
        let frozen = frozen_document(&group, &version);
        let typed = stored_read_accepts(&group, &version_text, frozen.clone());
        if typed {
            versions_checked += 1;
        } else {
            untyped.insert((group.clone(), version_text.clone()));
        }

        for identifier in schema_identifier_paths(&schema) {
            let name = identifier.dotted();
            let parts = identifier.parts();
            let valid_digits = match identifier.kind {
                IdentifierKind::Gtin => VALID_GTIN,
                IdentifierKind::Gln => VALID_GLN,
            };
            let wrong_digits = wrong_check_digit(valid_digits);
            let valid = with_leaf(
                &schema,
                &frozen,
                &parts,
                identifier_leaf(&schema, &identifier, valid_digits),
            );
            if registry.validate(&group, &version, &valid).is_err() {
                unfixturable.insert((group.clone(), version_text.clone(), name));
                continue;
            }
            let wrong = with_leaf(
                &schema,
                &frozen,
                &parts,
                identifier_leaf(&schema, &identifier, &wrong_digits),
            );
            assert!(
                registry.validate(&group, &version, &wrong).is_ok(),
                "{group} v{version_text} {name}: the schema refuses a wrong check digit, \
                 which no pattern can test"
            );
            if !typed {
                continue;
            }
            paths_checked += 1;

            let valid_read = stored_read(&group, &version_text, valid).unwrap_or_else(|error| {
                panic!(
                    "{group} v{version_text} {name}: a valid identifier is refused on read: {error}"
                )
            });
            assert!(
                is_typed(&valid_read),
                "{group} v{version_text} {name}: a valid identifier reads as Unread"
            );
            let wrong_read = stored_read(&group, &version_text, wrong).unwrap_or_else(|error| {
                panic!("{group} v{version_text} {name}: a wrong check digit is refused on read: {error}")
            });

            // The field the publish gate names for the wrong digit: the whole payload when it is
            // unread, the identifier's own field when it is an actor identifier read unverified.
            let field = match identifier.kind {
                IdentifierKind::Gtin => {
                    assert!(
                        !is_typed(&wrong_read),
                        "{group} v{version_text} {name}: a wrong GTIN must read as Unread"
                    );
                    "/productGroupData".to_owned()
                }
                IdentifierKind::Gln => {
                    let pointer = format!("/{}", identifier.path.join("/"));
                    let actor = wrong_read.product_group_data.as_ref().and_then(|data| {
                        data.actor_identifiers()
                            .into_iter()
                            .find(|(at, _)| *at == pointer)
                            .map(|(_, actor)| actor)
                    });
                    assert!(
                        matches!(actor, Some(ActorIdentifier::Gs1Unverified(_))),
                        "{group} v{version_text} {name}: a wrong GLN must read as an unverified \
                         actor identifier"
                    );
                    format!("/productGroupData{pointer}")
                }
            };

            let valid_gate = valid_read.validate();
            let wrong_gate = wrong_read.validate();
            assert!(
                !errors_at(&wrong_gate, &field).is_empty(),
                "{group} v{version_text} {name}: the publish gate does not refuse a wrong check \
                 digit at {field}"
            );
            assert!(
                errors_at(&valid_gate, &field).is_empty(),
                "{group} v{version_text} {name}: the publish gate refuses a valid identifier at \
                 {field}: {:?}",
                errors_at(&valid_gate, &field)
            );
        }
    }

    let listed_unfixturable: BTreeSet<(String, String, String)> = IDENTIFIER_UNFIXTURABLE
        .iter()
        .map(|(group, version, path, reason)| {
            assert!(
                !reason.is_empty(),
                "{group} v{version} {path} has no reason"
            );
            (
                (*group).to_owned(),
                (*version).to_owned(),
                (*path).to_owned(),
            )
        })
        .collect();
    let listed_untyped: BTreeSet<(String, String)> = NOT_TYPED_READABLE
        .iter()
        .map(|(group, version, reason)| {
            assert!(!reason.is_empty(), "{group} v{version} has no reason");
            ((*group).to_owned(), (*version).to_owned())
        })
        .collect();

    let mut problems = Vec::new();
    for entry in unfixturable.difference(&listed_unfixturable) {
        problems.push(format!("not fixturable and not listed: {entry:?}"));
    }
    for entry in listed_unfixturable.difference(&unfixturable) {
        problems.push(format!(
            "listed as not fixturable but its base validates: {entry:?}"
        ));
    }
    for entry in untyped.difference(&listed_untyped) {
        problems.push(format!(
            "no typed read, not listed as untypeable: {entry:?}"
        ));
    }
    for entry in listed_untyped.difference(&untyped) {
        problems.push(format!(
            "listed as untypeable but its read is typed: {entry:?}"
        ));
    }
    eprintln!(
        "{versions_checked} typed-readable shipped versions, {paths_checked} identifier paths \
         checked, {} not fixturable, {} not typed-readable",
        unfixturable.len(),
        untyped.len()
    );
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
