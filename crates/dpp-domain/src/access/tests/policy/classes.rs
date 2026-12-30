//! The classes a schema states: where they count, and what refuses the schema.

use serde_json::json;

use crate::Disclosure;

use super::super::super::policy::ProductGroupAccessPolicy;

/// A class nobody can read refuses the schema. Read past, one transposed character would publish
/// a field that was meant to be withheld, and nothing that uses the policy would notice.
///
/// Raising the default instead does not work: the policy is applied to the whole document, and
/// the envelope's public fields are declared in no product group schema, so a non-public default
/// would erase them.
#[test]
fn a_class_that_cannot_be_read_refuses_the_schema() {
    for class in [
        json!("restrcted"),
        json!("Restricted"),
        json!(""),
        json!(null),
        json!(["restricted"]),
    ] {
        // `known` has a class, because a schema without any is refused for that.
        let known = json!({ "type": "string", "x-disclosure": "public" });
        let property = json!({ "type": "string", "x-disclosure": class });
        let inside = json!({ "name": property });
        for (supplier, definitions) in [
            (property.clone(), json!({})),
            (json!({ "type": "array", "items": property }), json!({})),
            (json!({ "properties": inside }), json!({})),
            (
                json!({ "x-disclosure": "public", "properties": inside }),
                json!({}),
            ),
            (known.clone(), json!({ "party": property })),
        ] {
            let schema = json!({
                "properties": { "known": known, "supplier": supplier },
                "definitions": definitions,
            });
            let read = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string());
            assert!(read.is_none(), "{schema}");
        }
    }
}

/// A class counts wherever a schema can write it for one position.
#[test]
fn a_class_beside_the_property_counts_as_one_on_it() {
    let hidden = json!({ "type": "string", "x-disclosure": "restricted" });
    let party = json!({ "party": hidden });
    for schema in [
        json!({ "properties": { "supplier": hidden } }),
        json!({ "properties": { "supplier": { "$ref": "#/definitions/party" } }, "definitions": party }),
        json!({ "properties": { "supplier": { "$ref": "#/$defs/party" } }, "$defs": party }),
        json!({ "properties": { "supplier": { "allOf": [hidden] } } }),
        json!({ "properties": { "supplier": { "oneOf": [hidden, { "type": "null" }] } } }),
        json!({ "properties": { "supplier": { "if": {}, "then": hidden } } }),
        json!({ "properties": { "supplier": { "type": "array", "items": hidden } } }),
        // The stricter of two holds.
        json!({ "properties": { "supplier": { "x-disclosure": "public", "allOf": [hidden] } } }),
    ] {
        let policy = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string())
            .unwrap_or_else(|| panic!("refused: {schema}"));
        assert_eq!(
            policy.disclosure_for_field("supplier"),
            Disclosure::Restricted,
            "{schema}"
        );
    }
}

/// A class with no key to go by could never be applied.
#[test]
fn a_class_that_names_no_field_refuses_the_schema() {
    let hidden = json!({ "type": "string", "x-disclosure": "restricted" });
    let by_ref = json!({ "$ref": "#/definitions/party" });
    let with = |mut schema: serde_json::Value| {
        schema["definitions"] = json!({ "party": hidden });
        schema
    };
    for schema in [
        json!({ "x-disclosure": "restricted", "properties": {} }),
        json!({ "properties": { "extra": { "additionalProperties": hidden } } }),
        with(json!({ "properties": { "extra": { "additionalProperties": by_ref } } })),
        with(json!({ "properties": { "extra": { "patternProperties": { "^x": by_ref } } } })),
        with(json!({ "properties": { "extra": { "items": [by_ref] } } })),
    ] {
        let read = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string());
        assert!(read.is_none(), "{schema}");
    }
}

/// Under a keyword the policy does not read, a class is also found behind one reference after
/// another. A reference back to where it came from ends the search.
#[test]
fn a_class_behind_an_alias_under_an_unread_keyword_refuses_the_schema() {
    let schema = |alias: serde_json::Value| {
        json!({
            "properties": {
                "battery": {
                    "x-disclosure": "public",
                    "dependentSchemas": {
                        "x": { "properties": { "serial": { "$ref": "#/definitions/alias" } } }
                    },
                }
            },
            "definitions": {
                "alias": alias,
                "hidden": { "x-disclosure": "restricted" },
                "open": { "$ref": "#/definitions/alias" },
            }
        })
        .to_string()
    };
    let hidden = json!({ "$ref": "#/definitions/hidden" });
    for alias in [
        hidden.clone(),
        json!({ "type": "array", "items": hidden }),
        json!({ "oneOf": [{ "type": "null" }, hidden] }),
        json!({ "if": {}, "else": hidden }),
    ] {
        let read = ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema(alias.clone()));
        assert!(read.is_none(), "{alias}");
    }
    let circle = schema(json!({ "$ref": "#/definitions/open" }));
    assert!(ProductGroupAccessPolicy::from_schema("x", "1.0.0", &circle).is_some());
}

/// The rules do not tell two spellings of one name apart. Where each has readers the other has
/// not, no class is right for both.
#[test]
fn two_spellings_of_one_name_with_opposite_classes_refuse_the_schema() {
    let read = |other: &str, class: &str| {
        let schema = json!({ "properties": {
            "secret": { "x-disclosure": "conformity" },
            "SECRET": { "x-disclosure": "restricted" },
            other: { "type": "array", "items": { "x-disclosure": class } },
        }});
        ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string())
    };
    assert!(read("s-e-c-r-e-t", "individual").is_none());
    let model_and_item = json!({ "properties": {
        "secret": { "x-disclosure": "restricted" },
        "s_ecret": { "x-disclosure": "individual" },
    }});
    let model_and_item = model_and_item.to_string();
    assert!(ProductGroupAccessPolicy::from_schema("x", "1.0.0", &model_and_item).is_none());
    assert!(read("secrets", "individual").is_some());
    let policy = read("s-e-c-r-e-t", "public").expect("the strictest class holds");
    assert_eq!(
        policy.disclosure_for_field("secret"),
        Disclosure::Conformity
    );
}

/// Without one class there is nothing to decide by, and a policy that knows no schema leaves the
/// product data as it is.
#[test]
fn a_schema_without_any_class_is_refused() {
    let schema = json!({ "properties": { "supplier": { "type": "string" } } }).to_string();
    assert!(ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema).is_none());
}

/// A signature or a seal is evidence for authorities, whatever class a schema gives it.
#[test]
fn a_schema_does_not_hand_conformity_evidence_to_another_audience() {
    let schema = json!({ "properties": { "jwsSignature": { "x-disclosure": "individual" } } });
    let policy =
        ProductGroupAccessPolicy::from_schema("x", "1.0.0", &schema.to_string()).expect("a policy");
    assert_eq!(
        policy.disclosure_for_field("jwsSignature"),
        Disclosure::Conformity
    );
}
