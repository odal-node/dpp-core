//! A language map is a value, not a set of fields: its keys are language tags, and a tag is
//! classified by the field that holds the map, never by what its letters spell once the
//! separator is dropped.

use dpp_rules::common::language::canonical_language_tag;
use serde_json::json;

use crate::{Audience, Disclosure};

use super::super::filter::filter_by_audience;
use super::super::policy::{DocumentScope, ProductGroupAccessPolicy};
use super::common::filter_payload;

/// The policy a served battery passport is filtered by: the schema's classes and the envelope's.
fn served_policy() -> ProductGroupAccessPolicy {
    let registry = crate::schemas::VersionedSchemaRegistry::new();
    let (version, _) = registry.latest("battery").expect("battery has a schema");
    ProductGroupAccessPolicy::for_passport("battery", &version.to_string())
        .expect("current version yields a policy")
}

/// `se-AL` is Sweden and Albania as far as both code tables go, and `seal` once the hyphen is
/// dropped, which is an authority-only envelope key. The tag is the map's, not a field's.
#[test]
fn a_tag_that_spells_an_envelope_key_stays_in_its_public_map() {
    let policy = served_policy();
    let passport = json!({
        "productGroupData": {
            "extinguishingAgent": { "en-IE": "Sand", "se-AL": "Sand" }
        }
    });

    for audience in [Audience::Public, Audience::LegitimateInterest] {
        let decision = filter_by_audience(&passport, &policy, audience);

        assert_eq!(
            decision.filtered_data, passport,
            "{audience:?} must keep both languages of a public text: {:?}",
            decision.redacted_fields
        );
        assert!(decision.redacted_fields.is_empty());
    }
}

/// The only entry going leaves `{}`, which no `LocalizedText` reads back.
#[test]
fn a_map_is_never_left_empty_by_its_own_tags() {
    let policy = served_policy();
    let passport = json!({
        "productGroupData": { "extinguishingAgent": { "se-AL": "Sand" } }
    });

    let decision = filter_by_audience(&passport, &policy, Audience::Public);

    assert_eq!(decision.filtered_data, passport);
}

/// The map goes with its field: the entries of a text its field hides are hidden with it, in
/// whatever language, and are reported once, as the field.
#[test]
fn a_map_under_a_hidden_field_is_removed_whole() {
    let policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "note": { "type": "object", "x-disclosure": "restricted", "x-multilingual": true }
            }
        })
        .to_string(),
    )
    .expect("schema has a root properties map");
    let payload = json!({ "note": { "en-IE": "Sand", "se-AL": "Sand" } });

    let decision = filter_payload(&payload, &policy, Audience::Public);

    assert_eq!(decision.filtered_data, json!({}));
    assert_eq!(decision.redacted_fields, ["note"]);
}

/// A tag with no field above it is still a name, and read as one: only an entry of a map is
/// exempt from it.
#[test]
fn a_tag_with_no_field_above_it_is_still_classified_by_name() {
    let policy = served_policy();

    assert_eq!(
        policy.disclosure_for_key("se-AL", DocumentScope::Envelope),
        Disclosure::Conformity
    );
}

/// What lets a tag take its parent's class is that no field is called one. A schema that
/// named a field `se-AL` would have that field classed as its map.
#[test]
fn no_shipped_schema_names_a_field_like_a_language_tag() {
    let registry = crate::schemas::VersionedSchemaRegistry::new();
    let mut checked = 0usize;
    let mut named: Vec<String> = Vec::new();

    let mut look = |label: String, policy: &ProductGroupAccessPolicy| {
        for key in policy
            .field_disclosure
            .keys()
            .chain(policy.envelope_disclosure.keys())
        {
            checked += 1;
            if key
                .split('.')
                .any(|segment| canonical_language_tag(segment).is_ok())
            {
                named.push(format!("{label}: {key}"));
            }
        }
    };

    look(
        "the passport envelope".to_owned(),
        &ProductGroupAccessPolicy::passport_default(),
    );
    for product_group in registry.product_groups() {
        for version in registry.versions_for(product_group) {
            let json_text = registry
                .get(product_group, version)
                .expect("the registry listed it");
            let policy = ProductGroupAccessPolicy::from_schema(
                product_group,
                &version.to_string(),
                json_text,
            )
            .expect("policy builds from a listed schema");
            look(format!("{product_group} v{version}"), &policy);
        }
    }

    assert!(checked > 0, "no policy keys were checked at all");
    assert!(
        named.is_empty(),
        "a field is named like a language tag, and would be classed as the map above it: {named:?}"
    );
}
