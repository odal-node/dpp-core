//! What [`diff_schemas`](super::diff::diff_schemas) reports, and how it classifies it.

use serde_json::json;

use super::super::change::ChangeKind;
use super::super::diff::diff_schemas;

/// Two versions differing by one added property.
fn added_property() -> (serde_json::Value, serde_json::Value) {
    (
        json!({
            "type": "object",
            "required": ["gtin"],
            "properties": { "gtin": { "type": "string", "pattern": "^[0-9]{14}$" } }
        }),
        json!({
            "type": "object",
            "required": ["gtin"],
            "properties": {
                "gtin": { "type": "string", "pattern": "^[0-9]{14}$" },
                "recycledContentPct": { "type": "number", "minimum": 0.0 }
            }
        }),
    )
}

#[test]
fn an_added_property_is_named_and_classified_as_an_addition() {
    let (prev, next) = added_property();
    let diff = diff_schemas(&prev, &next);

    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].path, "recycledContentPct");
    assert_eq!(diff.properties[0].kind, ChangeKind::Added);
    assert_eq!(diff.properties[0].after, "number");
    assert!(diff.is_purely_additive());
}

/// The distinction the report exists to draw: a tightened pattern is not an
/// addition, and reading it as one is how a narrowing change gets waved through.
#[test]
fn a_changed_pattern_is_a_constraint_change_not_an_addition() {
    let prev = json!({
        "properties": { "countryOfOrigin": { "type": "string", "pattern": "^[A-Z]{2}$" } }
    });
    let next = json!({
        "properties": { "countryOfOrigin": { "type": "string", "pattern": "^(DE|FR)$" } }
    });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].kind, ChangeKind::ConstraintChanged);
    assert_eq!(diff.properties[0].path, "countryOfOrigin");
    assert!(diff.properties[0].before.contains("^[A-Z]{2}$"));
    assert!(diff.properties[0].after.contains("^(DE|FR)$"));
    assert!(!diff.is_purely_additive());
}

#[test]
fn a_changed_type_is_reported_as_a_type_change() {
    let prev = json!({ "properties": { "weight": { "type": "string" } } });
    let next = json!({ "properties": { "weight": { "type": "number" } } });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].kind, ChangeKind::TypeChanged);
    assert_eq!(diff.properties[0].before, "string");
    assert_eq!(diff.properties[0].after, "number");
}

#[test]
fn a_removed_property_is_reported() {
    let (next, prev) = added_property(); // reversed
    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].kind, ChangeKind::Removed);
    assert_eq!(diff.properties[0].path, "recycledContentPct");
}

/// A field added inside a sub-object must not read as a change to the object.
#[test]
fn a_nested_addition_is_reported_at_its_full_path() {
    let prev = json!({
        "properties": {
            "stateOfHealth": { "type": "object", "properties": { "pct": { "type": "number" } } }
        }
    });
    let next = json!({
        "properties": {
            "stateOfHealth": {
                "type": "object",
                "properties": {
                    "pct": { "type": "number" },
                    "measuredAt": { "type": "string", "format": "date-time" }
                }
            }
        }
    });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].path, "stateOfHealth/measuredAt");
    assert_eq!(diff.properties[0].kind, ChangeKind::Added);
}

/// Array element schemas are walked too, under a `[]` segment.
#[test]
fn an_addition_inside_array_items_is_reported() {
    let prev = json!({
        "properties": {
            "materials": {
                "type": "array",
                "items": { "type": "object", "properties": { "name": { "type": "string" } } }
            }
        }
    });
    let next = json!({
        "properties": {
            "materials": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "weightKg": { "type": "number" }
                    }
                }
            }
        }
    });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].path, "materials/[]/weightKg");
}

#[test]
fn a_newly_required_property_is_reported_and_is_not_additive() {
    let prev = json!({ "required": ["gtin"], "properties": { "gtin": { "type": "string" } } });
    let next = json!({
        "required": ["gtin", "batchId"],
        "properties": { "gtin": { "type": "string" }, "batchId": { "type": "string" } }
    });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.required_added, vec!["batchId".to_owned()]);
    assert!(diff.required_removed.is_empty());
    assert!(
        !diff.is_purely_additive(),
        "adding a property and requiring it are different changes, and the \
         second is not additive for a document that omits it"
    );
}

#[test]
fn identical_schemas_produce_an_empty_diff() {
    let (prev, _) = added_property();
    let diff = diff_schemas(&prev, &prev);
    assert!(diff.is_empty());
    assert!(diff.is_purely_additive(), "an empty diff adds nothing");
}

/// A requirement inside an array's items binds every row, so dropping one is a
/// change of obligation. Only the root's `required` used to be compared, which made
/// this diff empty and its bump "additive".
#[test]
fn a_requirement_dropped_inside_array_items_is_reported_at_its_path() {
    let rows = |required: serde_json::Value| {
        json!({
            "type": "object",
            "properties": {
                "lines": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": required,
                        "properties": {
                            "description": { "type": "string" },
                            "reason": { "type": "string" }
                        }
                    }
                }
            }
        })
    };

    let diff = diff_schemas(
        &rows(json!(["description", "reason"])),
        &rows(json!(["description"])),
    );
    assert_eq!(diff.required_removed, vec!["lines/[]/reason".to_owned()]);
    assert!(diff.required_added.is_empty());
    assert!(!diff.is_empty());
    assert!(!diff.is_purely_additive());
}

/// The same inside a sub-object, and a requirement added there is not additive.
#[test]
fn a_requirement_added_inside_a_sub_object_is_reported_at_its_path() {
    let entity = |required: serde_json::Value| {
        json!({
            "type": "object",
            "properties": {
                "entity": {
                    "type": "object",
                    "required": required,
                    "properties": { "name": { "type": "string" }, "id": { "type": "string" } }
                }
            }
        })
    };

    let diff = diff_schemas(&entity(json!(["name"])), &entity(json!(["name", "id"])));
    assert_eq!(diff.required_added, vec!["entity/id".to_owned()]);
    assert!(!diff.is_purely_additive());
}

/// A property may be of more than one type, and the report names them all.
#[test]
fn a_property_of_several_types_is_reported_with_all_of_them() {
    let prev = json!({ "properties": { "note": { "type": "string" } } });
    let next = json!({ "properties": { "note": { "type": ["string", "null"] } } });

    let diff = diff_schemas(&prev, &next);
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].before, "string");
    assert_eq!(diff.properties[0].after, "string|null");
}

/// The values of a list are held to a constraint of their own, and it can change while the list
/// does not.
#[test]
fn a_changed_code_of_an_array_is_reported_under_its_items() {
    let symbols = |code: &str| json!({ "properties": { "symbols": { "type": "array", "items": { "type": "string", "enum": [code] } } } });

    let diff = diff_schemas(&symbols("lead"), &symbols("leadSymbol"));
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].path, "symbols/[]");
    assert_eq!(diff.properties[0].before, r#"enum=["lead"]"#);
    assert!(!diff.is_purely_additive());
}

/// A definition is compared wherever a property points to it.
#[test]
fn a_change_inside_a_definition_is_reported_where_it_is_used() {
    let histogram = |unit: &str| {
        json!({
            "properties": { "temperature": { "$ref": "#/definitions/histogram" } },
            "definitions": { "histogram": { "type": "object", "properties": { "unit": { "const": unit } } } }
        })
    };

    let diff = diff_schemas(&histogram("celsius"), &histogram("degreeCelsius"));
    assert_eq!(diff.properties.len(), 1);
    assert_eq!(diff.properties[0].path, "temperature/unit");
}

/// A definition that contains itself is compared once and not for ever.
#[test]
fn a_definition_that_contains_itself_ends() {
    let tree = |extra: &str| {
        json!({
            "properties": { "part": { "$ref": "#/definitions/part" } },
            "definitions": { "part": { "properties": { "part": { "$ref": "#/definitions/part" }, extra: { "type": "string" } } } }
        })
    };

    let diff = diff_schemas(&tree("name"), &tree("title"));
    assert_eq!(diff.properties.len(), 2);
}

/// One version can write out what the other points to. That is another way to state the same
/// schema, also where the definition contains itself.
#[test]
fn a_definition_written_out_in_place_is_no_change() {
    let pointer = || json!({ "$ref": "#/definitions/part" });
    let part = |inside: serde_json::Value| json!({ "type": "object", "properties": { "name": { "type": "string" }, "part": inside } });
    let schema = |used: serde_json::Value, definition: serde_json::Value| {
        json!({
            "properties": { "part": used },
            "definitions": { "part": definition }
        })
    };
    let short = schema(pointer(), part(pointer()));
    let long = schema(part(part(pointer())), part(part(pointer())));

    assert!(diff_schemas(&short, &long).is_empty());
    assert!(diff_schemas(&long, &short).is_empty());

    // A change inside the definition is still found, and once.
    let renamed = schema(
        pointer(),
        json!({ "type": "object", "properties": { "title": { "type": "string" }, "part": pointer() } }),
    );
    let diff = diff_schemas(&short, &renamed);
    let paths: Vec<&str> = diff.properties.iter().map(|c| c.path.as_str()).collect();
    assert_eq!(paths, ["part/name", "part/title"]);
}
