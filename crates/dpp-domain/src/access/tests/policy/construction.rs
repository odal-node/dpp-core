//! Schema-driven policy construction, pinned: the rules a schema must satisfy to
//! yield a policy at all, and the conservative reading of conditional, dotted,
//! conflicting and budget-exceeding shapes. Split from `derivation.rs` by size.

use serde_json::json;

use crate::test_support::{POINTS_2_AND_3, POINTS_2_AND_4};
use crate::{Disclosure, DisclosureSet};

use super::super::super::policy::{DocumentScope, ProductGroupAccessPolicy};
use super::super::common::battery_policy;

/// A restriction declared inside `then` is enforced, although the branch may not
/// apply: the walk collects conditional rules unconditionally, which is the safe
/// error. Before, the branch was not read and the field fell to `Public`.
#[test]
fn a_restriction_inside_a_conditional_branch_is_enforced() {
    let schema = json!({
        "properties": { "name": { "type": "string" } },
        "if": { "properties": { "name": { "const": "x" } } },
        "then": { "properties": {
            "safetyMeasures": { "type": "string", "x-disclosure": "restricted" }
        } },
    });
    let policy = ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string())
        .expect("has properties");
    assert_eq!(
        policy.disclosure_for_field("safetyMeasures"),
        Disclosure::Restricted
    );
}

/// A property name containing a dot cannot be expressed as a policy path: the
/// dot reads as a segment boundary, and the property's own rule would never
/// match it. Such a schema yields no policy rather than a partial one.
#[test]
fn a_dotted_property_name_refuses_the_whole_schema() {
    let schema = json!({
        "properties": {
            "supplier.secret": { "type": "string", "x-disclosure": "restricted" },
            "name": { "type": "string" },
        },
    });
    assert!(
        ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string()).is_none()
    );
}

/// The schemas are draft-07, so its own spellings of the unread keywords, and the
/// tuple form of `items`, refuse a schema that hides an annotation in them.
#[test]
fn an_annotation_under_a_draft_07_keyword_the_walk_does_not_read_refuses_the_schema() {
    let hidden = json!({ "type": "string", "x-disclosure": "restricted" });
    for schema in [
        json!({ "properties": { "a": { "type": "object" } },
                "dependencies": { "a": { "properties": { "secret": hidden } } } }),
        json!({ "properties": { "a": { "type": "array", "items": [{ "type": "string" }],
                                       "additionalItems": hidden } } }),
        json!({ "properties": { "a": { "type": "array", "items": [hidden] } } }),
    ] {
        assert!(
            ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string())
                .is_none(),
            "{schema}"
        );
    }
}

/// Two classes for one path, of which each has readers the other has not, have no class that is
/// safe for both, so the schema is refused. A battery's purchaser reads `individual` and none of
/// the others. Of `restricted` and `conformity` the stricter one is safe, and of two parts of
/// `restricted` the whole.
#[test]
fn two_classes_with_other_readers_for_one_path_refuse_the_schema() {
    let read = |one: &str, other: &str| {
        let schema = json!({
            "properties": { "x": { "type": "string", "x-disclosure": one } },
            "allOf": [ { "properties": { "x": { "type": "string", "x-disclosure": other } } } ],
        });
        ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string())
    };
    for class in [
        "conformity",
        "restricted",
        "composition",
        "parts",
        "dismantling",
        "safety",
    ] {
        assert!(read(class, "individual").is_none(), "{class}");
        assert!(read("individual", class).is_none(), "{class}");
    }
    for (one, other, kept) in [
        ("restricted", "conformity", Disclosure::Conformity),
        ("composition", "parts", Disclosure::Restricted),
        ("safety", "restricted", Disclosure::Restricted),
        ("dismantling", "public", Disclosure::Dismantling),
    ] {
        let policy = read(one, other).expect("a policy");
        assert_eq!(policy.disclosure_for_field("x"), kept, "{one} {other}");
    }
}

/// A reference graph that expands to millions of visits is refused by the walk's
/// budget. Each level below refers to the one beneath it twice, so the walk costs
/// 2^20 visits for a schema of about twenty small definitions.
#[test]
fn a_schema_whose_references_expand_past_the_work_budget_is_refused() {
    let mut definitions = serde_json::Map::new();
    definitions.insert("d0".to_owned(), json!({ "type": "object" }));
    for depth in 1..=20 {
        let below = format!("#/definitions/d{}", depth - 1);
        definitions.insert(
            format!("d{depth}"),
            json!({ "allOf": [ { "$ref": below }, { "$ref": below } ] }),
        );
    }
    let schema = json!({
        "properties": { "x": { "$ref": "#/definitions/d20" } },
        "definitions": definitions,
    });
    assert!(
        ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string()).is_none()
    );
}

/// A product rule that opens a universal conformity field at a deeper path does
/// not make it visible: the universal class is a floor under every path.
#[test]
fn a_product_rule_cannot_open_a_universal_conformity_field() {
    let schema = json!({
        "properties": { "supplier": { "properties": {
            "jwsSignature": { "type": "string", "x-disclosure": "public" }
        } } },
    });
    let policy = ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string())
        .expect("has properties");
    assert_eq!(
        policy.disclosure_for_path(
            &["supplier", "jwsSignature"],
            DocumentScope::ProductGroupData
        ),
        Disclosure::Conformity
    );
}

/// The whole-passport filter never returns the proofs at the root, whoever asks:
/// each carries a payload that can hold content the audience may not see.
#[test]
fn the_whole_passport_filter_drops_root_proofs_for_every_audience() {
    let policy = battery_policy();
    let data = json!({ "id": "p1", "jwsSignature": "a.b.c" });
    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_3, POINTS_2_AND_4] {
        let served =
            super::super::super::filter::filter_by_classes(&data, &policy, classes).filtered_data;
        assert!(served.get("jwsSignature").is_none(), "{classes:?}");
    }
}

/// A personal-data statement is withheld together with the field it describes.
/// `secret` is conformity evidence, which a legitimate-interest reader may not see,
/// so its statement goes too; `name` is public, so its statement stays.
#[test]
fn a_personal_data_statement_is_withheld_with_the_field_it_describes() {
    let schema = json!({ "properties": {
        "secret": { "type": "string", "x-disclosure": "conformity" },
        "name": { "type": "string", "x-disclosure": "public" },
    } });
    let policy = ProductGroupAccessPolicy::from_schema("battery", "9.9.9", &schema.to_string())
        .expect("has properties");
    let data = json!({
        "productGroupData": { "secret": "s", "name": "n" },
        "personalData": {
            "secret": { "statement": "about secret" },
            "name": { "statement": "about name" },
        },
    });

    let served = super::super::super::filter::filter_by_classes(&data, &policy, POINTS_2_AND_4)
        .filtered_data;
    let statements = served["personalData"].as_object().expect("statements kept");
    assert!(statements.contains_key("name"));
    assert!(!statements.contains_key("secret"));
}
