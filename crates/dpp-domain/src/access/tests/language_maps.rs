//! A language map is a value, not a set of fields: its keys are language tags, and a tag is
//! classified by the field that holds the map, never by what its letters spell once the
//! separator is dropped.

use dpp_rules::common::language::canonical_language_tag;
use serde_json::json;

use crate::{Audience, Disclosure};

use super::super::filter::filter_by_audience;
use super::super::policy::{DocumentScope, ProductGroupAccessPolicy};
use super::common::{default_restricted, filter_payload};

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
                    "x-disclosure": "public",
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
fn a_position_in_a_whole_passport_starts_below_the_first_product_group_data() {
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

/// A shipped passport has no field called like a language tag, so a tag key in one is always an
/// entry of a map.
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

/// A position is the schema's own spelling. Fields are matched without case or separators, so
/// `noteText` answers to the rule for `note_text`, but it is not the map that name declares.
#[test]
fn an_object_spelled_like_a_declared_map_is_not_one() {
    let policy = default_restricted(&json!({ "properties": {
        "note_text": { "type": "object", "x-disclosure": "public", "x-multilingual": true },
        "noteText": { "type": "object", "x-disclosure": "public" }
    } }))
    .expect("policy");

    for spelling in ["noteText", "NOTE_TEXT", "note-text", "notetext"] {
        let payload = json!({ spelling: { "en-IE": "secret" } });

        let public = filter_payload(&payload, &policy, Audience::Public);

        assert_eq!(public.filtered_data, json!({ spelling: {} }));
    }

    let map = json!({ "note_text": { "en-IE": "open", "se-AL": "open" } });
    assert_eq!(
        filter_payload(&map, &policy, Audience::Public).filtered_data,
        map
    );
}

/// Only texts keyed by language are a language map. Anything else at a declared position is read
/// as the object it is, so nothing nested in it is served on the map's class.
#[test]
fn a_declared_map_that_holds_anything_but_texts_is_walked_as_an_object() {
    let policy = default_restricted(&json!({ "properties": {
        "note": { "type": "object", "x-disclosure": "public", "x-multilingual": true }
    } }))
    .expect("policy");

    for value in [
        json!({ "en-IE": { "hidden": "secret" } }),
        json!({ "en-IE": ["secret"] }),
        json!({ "en-IE": "secret", "hidden": "secret" }),
        json!({ "zz-ZZ": "secret" }),
    ] {
        let payload = json!({ "note": value });

        let public = filter_payload(&payload, &policy, Audience::Public);

        assert!(
            !public.filtered_data.to_string().contains("secret"),
            "{payload} was served as {}",
            public.filtered_data
        );
    }
}

/// A policy can also be written by hand, or read back from JSON, and hold a rule for one language
/// of a declared map. The rule is honoured: the map is then walked, and that text withheld.
#[test]
fn a_rule_that_names_a_language_still_governs_it() {
    for rule in [
        "note.en-IE",
        "note.en-ie",
        "note.en_IE",
        "Note.enIE",
        "parent.note.en-IE",
        "en-IE",
        "en_ie",
    ] {
        let mut policy = default_restricted(&json!({ "properties": {
            "note": { "type": "object", "x-disclosure": "public", "x-multilingual": true }
        } }))
        .expect("policy");
        policy.default_disclosure = Disclosure::Public;
        policy
            .field_disclosure
            .insert(rule.to_owned(), Disclosure::Restricted);
        let payload = json!({ "note": { "en-IE": "secret", "de-DE": "open" } });

        let public = filter_payload(&payload, &policy, Audience::Public);

        assert_eq!(
            public.filtered_data,
            json!({ "note": { "de-DE": "open" } }),
            "{rule}"
        );
    }

    let mut policy = default_restricted(&json!({ "properties": {
        "note": { "type": "object", "x-disclosure": "public", "x-multilingual": true }
    } }))
    .expect("policy");
    // A rule for another object is not a rule for this map, and neither is a field name that
    // spells a tag once the hyphen is dropped: `seal` for `se-AL`, `name` for `na-ME`.
    for rule in ["elsewhere.en-IE", "seal", "elsewhere.name", "name"] {
        policy
            .field_disclosure
            .insert(rule.to_owned(), Disclosure::Restricted);
    }
    let payload = json!({ "note": { "en-IE": "open", "na-ME": "open", "se-AL": "open" } });
    assert_eq!(
        filter_payload(&payload, &policy, Audience::Public).filtered_data,
        payload
    );
}

/// A key is one step of a position whatever it holds, so a key written `block.note` is not the
/// `note` of a `block`.
#[test]
fn a_key_with_a_dot_is_one_step() {
    let policy = default_restricted(&json!({ "properties": {
        "block": { "x-disclosure": "public", "properties": {
            "note": { "x-disclosure": "public", "x-multilingual": true }
        } }
    } }))
    .expect("policy");
    let text = json!({ "en-IE": "open" });

    assert!(policy.is_language_map(&[Some("block"), Some("note")], &text));
    assert!(!policy.is_language_map(&[Some("block.note")], &text));
    assert!(!policy.is_language_map(&[Some("note")], &text));
    assert!(!policy.is_language_map(&[Some("outer"), Some("block"), Some("note")], &text));
}

/// Every map a shipped schema declares is served whole to an audience its field is open to, in a
/// language whose tag spells an authority-only field, and withheld whole from one it is not.
#[test]
fn every_shipped_language_map_goes_with_its_field() {
    let registry = crate::schemas::VersionedSchemaRegistry::new();
    let mut maps = 0usize;
    for product_group in registry.product_groups() {
        for version in registry.versions_for(product_group) {
            let policy =
                ProductGroupAccessPolicy::for_passport(product_group, &version.to_string())
                    .expect("policy builds from a listed schema");
            for declared in &policy.language_map_paths {
                maps += 1;
                let at = |value: serde_json::Value| {
                    let nested = declared.iter().rev().fold(value, |inner, step| match step {
                        Some(key) => json!({ key: inner }),
                        None => json!([inner]),
                    });
                    json!({ "productGroupData": nested })
                };
                let passport = at(json!({ "en-IE": "text", "se-AL": "text" }));
                for audience in [
                    Audience::Public,
                    Audience::LegitimateInterest,
                    Audience::Authority,
                ] {
                    let field_is_open = {
                        let scalar = at(json!("text"));
                        filter_by_audience(&scalar, &policy, audience).filtered_data == scalar
                    };
                    let served = filter_by_audience(&passport, &policy, audience).filtered_data;
                    if field_is_open {
                        assert_eq!(served, passport, "{declared:?} for {audience:?}");
                    } else {
                        assert!(
                            !served.to_string().contains("text"),
                            "{declared:?} for {audience:?}: {served}"
                        );
                    }
                }
            }
        }
    }
    assert!(maps >= 15, "{maps} maps were checked");
}
