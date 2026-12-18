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

fn policy_with_product_group_data_property() -> ProductGroupAccessPolicy {
    let mut policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "productGroupData": {
                    "type": "object",
                    "properties": {
                        "container": {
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
    policy.envelope_disclosure = ProductGroupAccessPolicy::passport_default().envelope_disclosure;
    policy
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

#[test]
fn a_payload_property_named_product_group_data_is_not_treated_as_the_envelope() {
    let policy = policy_with_product_group_data_property();
    let payload = json!({
        "productGroupData": { "container": { "se-AL": "Sand" } }
    });

    let decision = filter_payload(&payload, &policy, Audience::Public);

    assert_eq!(decision.filtered_data, payload);
}

#[test]
fn a_whole_passport_strips_only_its_envelope_product_group_data_segment() {
    let policy = policy_with_product_group_data_property();
    let passport = json!({
        "productGroupData": {
            "productGroupData": { "container": { "se-AL": "Sand" } }
        }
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

/// A custom schema: a public `container`, and one property of it named like a language tag
/// that the schema classes as `child_class`.
fn container_policy(tag: &str, child_class: &str) -> ProductGroupAccessPolicy {
    let mut policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "container": {
                    "type": "object",
                    "x-disclosure": "public",
                    "x-multilingual": true,
                    "properties": {
                        tag: { "type": "string", "x-disclosure": child_class }
                    }
                }
            }
        })
        .to_string(),
    )
    .expect("schema has a root properties map");
    // The envelope's keys apply anywhere, `seal` among them, as they do to a served passport.
    policy.envelope_disclosure = ProductGroupAccessPolicy::passport_default().envelope_disclosure;
    policy
}

/// A rule a schema states for a tag-named property governs that property. The tag is inherited
/// from the map's field only where no rule names it: a restricted `container.en-IE` under a
/// public `container` is withheld, as it was before tags were read as map entries.
#[test]
fn an_explicit_rule_for_a_tag_named_child_governs_it() {
    let policy = container_policy("en-IE", "restricted");
    let payload = json!({ "container": { "en-IE": "secret" } });

    let public = filter_payload(&payload, &policy, Audience::Public);

    assert!(
        !public.filtered_data.to_string().contains("secret"),
        "the public audience must not receive a restricted child: {:?}",
        public.filtered_data
    );
    assert_eq!(public.redacted_fields, ["container.en-IE"]);

    let interested = filter_payload(&payload, &policy, Audience::LegitimateInterest);

    assert_eq!(
        interested.filtered_data, payload,
        "an audience the class is open to still receives it"
    );
}

/// The rule is the child's own: a sibling tag the schema says nothing about is an entry of the
/// map and keeps its parent's class.
#[test]
fn a_sibling_tag_with_no_rule_of_its_own_inherits_its_parent() {
    let policy = container_policy("en-IE", "restricted");
    let payload = json!({ "container": { "en-IE": "secret", "se-AL": "open" } });

    let public = filter_payload(&payload, &policy, Audience::Public);

    assert_eq!(
        public.filtered_data,
        json!({ "container": { "se-AL": "open" } })
    );
    assert_eq!(public.redacted_fields, ["container.en-IE"]);
}

/// A name that matches only once the separators are dropped is not a rule for the tag. `seal`
/// is authority-only, and `container.se-AL` is a rule of its own, public: the child is
/// classified by that rule, not floored by the envelope key it spells.
#[test]
fn an_explicit_rule_is_not_overruled_by_an_envelope_key_it_spells() {
    let policy = container_policy("se-AL", "public");

    assert_eq!(
        policy.disclosure_for_path(&["container", "se-AL"], DocumentScope::ProductGroupData),
        Disclosure::Public
    );
    assert_eq!(
        policy.disclosure_for_path(&["seal"], DocumentScope::ProductGroupData),
        Disclosure::Conformity,
        "the envelope field itself is still what it was"
    );
}

/// A bare rule names the tag at any depth, and a tag is read in either case, so a rule written
/// `en-ie` governs a key written `en-IE`.
#[test]
fn a_bare_rule_for_a_tag_governs_it_whatever_the_case() {
    let mut policy = served_policy();
    policy
        .field_disclosure
        .insert("en-ie".to_owned(), Disclosure::Restricted);

    assert_eq!(
        policy.disclosure_for_path(&["container", "en-IE"], DocumentScope::ProductGroupData),
        Disclosure::Restricted
    );
}

/// The issuer pads an object's `_sd` array to what the policy can hide there, and it hides what
/// this lookup says to hide, so a restricted tag-named child must be counted.
#[test]
fn a_restricted_tag_named_child_is_counted_as_concealable() {
    let policy = container_policy("en-IE", "restricted");

    assert_eq!(
        policy.concealable_members(&["container"], DocumentScope::ProductGroupData),
        1
    );
}

/// A shipped passport has no field called like a language tag, so a tag key in one is always an
/// entry of a map and takes its parent's class. A schema that named a field like a tag would
/// have a rule of its own govern that field (`an_explicit_rule_for_a_tag_named_child_governs_it`),
/// and whoever adds one should decide that is what they mean, since the same key could as well
/// be an entry of a map.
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
        "a field is named like a language tag, which the entries of a map are also called: {named:?}"
    );
}

fn ordinary_container_policy() -> ProductGroupAccessPolicy {
    let mut policy = ProductGroupAccessPolicy::from_schema(
        "test",
        "1.0.0",
        &json!({
            "properties": {
                "container": { "type": "object", "x-disclosure": "public" }
            }
        })
        .to_string(),
    )
    .expect("schema has a root properties map");
    policy.default_disclosure = Disclosure::Restricted;
    policy
}

#[test]
fn a_tag_shaped_child_of_an_ordinary_object_uses_the_default_class() {
    let policy = ordinary_container_policy();
    let payload = json!({ "container": { "en-IE": "secret" } });

    let public = filter_payload(&payload, &policy, Audience::Public);

    assert_eq!(public.filtered_data, json!({ "container": {} }));
    assert_eq!(public.redacted_fields, ["container.en-IE"]);
}

#[test]
fn a_tag_shaped_child_of_an_ordinary_object_keeps_normalized_rule_matching() {
    let mut policy = ordinary_container_policy();
    policy.default_disclosure = Disclosure::Public;
    policy
        .field_disclosure
        .insert("seal".to_owned(), Disclosure::Restricted);

    assert_eq!(
        policy.disclosure_for_path(&["container", "se-AL"], DocumentScope::ProductGroupData),
        Disclosure::Restricted
    );
}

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
    assert_eq!(
        restored.disclosure_for_path(&["note", "en-IE"], DocumentScope::ProductGroupData),
        Disclosure::Public
    );
}
