//! How a schema's `x-multilingual` mark becomes a position in the policy, and which marks refuse the
//! schema.

use serde_json::json;

use crate::{Audience, Disclosure};

use super::super::policy::ProductGroupAccessPolicy;
use super::common::{default_restricted, filter_payload};

#[test]
fn a_definition_only_map_does_not_mark_a_same_named_document_field() {
    let mut policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "note": { "type": "object", "x-disclosure": "public" }
            },
            "definitions": {
                "localized": {
                    "type": "object",
                    "properties": {
                        "note": {
                            "type": "object",
                            "x-disclosure": "public",
                            "x-multilingual": true
                        }
                    }
                }
            }
        })
        .to_string(),
    )
    .expect("schema has a root properties map");
    policy.default_disclosure = Disclosure::Restricted;
    let payload = json!({ "note": { "en-IE": "secret" } });

    let public = filter_payload(&payload, &policy, Audience::Public);

    assert_eq!(public.filtered_data, json!({ "note": {} }));
    assert_eq!(public.redacted_fields, ["note.en-IE"]);
}

#[test]
fn declared_map_paths_survive_policy_serialization() {
    let mut policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "note": {
                    "type": "object",
                    "x-disclosure": "public",
                    "x-multilingual": true
                }
            }
        })
        .to_string(),
    )
    .expect("schema has a root properties map");
    policy.default_disclosure = Disclosure::Restricted;
    let serialized = serde_json::to_value(&policy).expect("serialize policy");

    assert_eq!(serialized["languageMapPaths"], json!(["note"]));
    let restored: ProductGroupAccessPolicy =
        serde_json::from_value(serialized).expect("deserialize policy");

    assert_eq!(restored.language_map_paths, policy.language_map_paths);
    let payload = json!({ "note": { "en-IE": "open" } });
    assert_eq!(
        filter_payload(&payload, &restored, Audience::Public).filtered_data,
        payload
    );
}

/// A mark that holds only when a condition does cannot be applied always: it would open an
/// ordinary object's unlisted members wherever the condition fails. The schema is refused.
#[test]
fn a_mark_inside_a_condition_refuses_the_schema() {
    let marked = json!({ "properties": { "note": { "x-multilingual": true } } });
    let schema = |keyword: &str, branch: serde_json::Value| {
        json!({
            "properties": { "note": { "type": "object", "x-disclosure": "public" } },
            keyword: branch
        })
    };

    for keyword in ["if", "then", "else"] {
        assert!(
            default_restricted(&schema(keyword, marked.clone())).is_none(),
            "{keyword}"
        );
    }
    for keyword in ["anyOf", "oneOf"] {
        assert!(
            default_restricted(&schema(keyword, json!([marked.clone()]))).is_none(),
            "{keyword}"
        );
    }
    assert!(
        default_restricted(&schema("allOf", json!([marked]))).is_some(),
        "every branch of allOf applies, so its mark is unconditional"
    );
}

/// A mark that contradicts itself refuses the schema: a map has no members, a mark is `true` or
/// left out, and a class beneath the mark could never be applied.
#[test]
fn a_mark_that_contradicts_itself_refuses_the_schema() {
    for note in [
        json!({ "x-multilingual": true, "properties": { "en-IE": { "x-disclosure": "restricted" } } }),
        json!({ "x-multilingual": true, "$ref": "#/definitions/text" }),
        json!({ "x-multilingual": true, "then": { "minProperties": 2 } }),
        json!({ "x-multilingual": false }),
        json!({ "x-multilingual": true, "additionalProperties": { "x-disclosure": "restricted" } }),
    ] {
        let schema = json!({
            "properties": { "note": note },
            "definitions": { "text": { "type": "object" } }
        });

        assert!(default_restricted(&schema).is_none(), "{schema}");
    }
}

/// A shared definition may carry the mark, and an array may hold maps. The position is the one the
/// property gives them.
#[test]
fn a_mark_is_read_through_a_reference_and_through_items() {
    let policy = default_restricted(&json!({
        "properties": {
            "note": { "x-disclosure": "public", "$ref": "#/definitions/text" },
            "notes": { "x-disclosure": "public", "items": { "x-multilingual": true } }
        },
        "definitions": { "text": { "type": "object", "x-multilingual": true } }
    }))
    .expect("policy");
    let payload = json!({
        "note": { "se-AL": "open" },
        "notes": [{ "en-IE": "open" }, { "se-AL": "open", "de-DE": "open" }]
    });

    assert_eq!(
        filter_payload(&payload, &policy, Audience::Public).filtered_data,
        payload
    );
}

/// A mark under `items` says nothing about an object at the same key, and a mark on the key says
/// nothing about a list there. What the schema did not mark is walked member by member.
#[test]
fn a_list_of_maps_and_a_single_map_are_two_positions() {
    let mark = json!({ "x-multilingual": true });
    let in_a_list = json!({ "x-disclosure": "public", "items": mark });
    let in_two_lists = json!({ "x-disclosure": "public", "items": { "items": mark } });
    let single = json!({ "x-disclosure": "public", "x-multilingual": true });
    let member_of_an_item = json!({
        "x-disclosure": "public",
        "items": { "properties": { "title": single } }
    });
    let text = json!({ "en-IE": "text" });

    for (declared, matching, others) in [
        (
            in_a_list,
            json!([text]),
            vec![
                (text.clone(), json!({})),
                (json!([[text]]), json!([[{}]])),
                (json!({ "[]": text }), json!({})),
            ],
        ),
        (
            in_two_lists,
            json!([[text]]),
            vec![(json!([text]), json!([{}])), (text.clone(), json!({}))],
        ),
        (single, text.clone(), vec![(json!([text]), json!([{}]))]),
        (
            member_of_an_item,
            json!([{ "title": text }]),
            vec![
                (json!({ "title": text }), json!({ "title": {} })),
                (json!([{ "title": [text] }]), json!([{ "title": [{}] }])),
            ],
        ),
    ] {
        let policy = default_restricted(&json!({ "properties": { "notes": declared } }))
            .expect("the schema is read");
        let seen = |notes: &serde_json::Value| {
            filter_payload(&json!({ "notes": notes }), &policy, Audience::Public).filtered_data
        };

        assert_eq!(seen(&matching), json!({ "notes": matching }), "{declared}");
        for (other, visible) in others {
            assert_eq!(
                seen(&other),
                json!({ "notes": visible }),
                "{declared} {other}"
            );
        }
    }
}

/// `[]` after a key is how a position writes a list, so a property that ends in it could not be
/// told from one.
#[test]
fn a_property_named_like_a_list_step_refuses_the_schema() {
    for name in ["notes[]", "[]"] {
        let schema = json!({ "properties": { name: { "x-disclosure": "public" } } });

        assert!(default_restricted(&schema).is_none(), "{name}");
    }
}
