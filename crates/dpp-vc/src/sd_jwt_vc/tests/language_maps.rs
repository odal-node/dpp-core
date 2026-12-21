//! A language map is one value to the issuer, as it is to the access filter: signed whole in the
//! clear or concealed whole, and never entry by entry unless a rule asks for that.

use std::collections::{BTreeSet, HashMap};

use base64::Engine;
use serde_json::{Value, json};

use dpp_domain::access::ProductGroupAccessPolicy;
use dpp_domain::{Disclosure, ProductGroup};

use super::super::vct_for;
use super::common::*;
use crate::test_support::temp_store;

/// A policy whose schema declares a language map at `note_text`. `seal` is an envelope field that
/// spells `se-AL` once the hyphen is dropped.
fn policy(fields: &[(&str, Disclosure)], default: Disclosure) -> ProductGroupAccessPolicy {
    ProductGroupAccessPolicy {
        name: "language-maps".into(),
        product_group: "battery".into(),
        field_disclosure: fields
            .iter()
            .map(|(field, class)| ((*field).to_owned(), *class))
            .collect(),
        language_map_paths: BTreeSet::from([vec![Some("note_text".to_owned())]]),
        envelope_disclosure: HashMap::from([
            ("seal".to_owned(), Disclosure::Conformity),
            ("productGroupData".to_owned(), Disclosure::Public),
        ]),
        default_disclosure: default,
        public_envelope_fields: Default::default(),
    }
}

/// Issue a credential over `data` and return it with the claims the issuer signed.
fn issued(
    name: &str,
    policy: &ProductGroupAccessPolicy,
    data: &Value,
) -> (dpp_crypto::sd_jwt::SdJwt, Value) {
    let store = temp_store(name, KEY_ID);
    let payload = json!({
        "id": "018f3a4c-0000-7000-8000-000000000001",
        "productGroup": "battery",
        "schemaVersion": SCHEMA_VERSION,
        "productGroupData": data,
    });
    let credential = super::super::issue(
        &store,
        KEY_ID,
        &payload,
        policy,
        &super::super::Issuance {
            issuer: ISSUER,
            vct: &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
            issued_at: ISSUED_AT,
            expires_at: Some(EXPIRES_AT),
            not_before: None,
            holder_key: None,
            status: None,
        },
    )
    .expect("issue");
    let signed = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(credential.jwt().split('.').nth(1).unwrap())
        .unwrap();
    let signed = serde_json::from_slice(&signed).unwrap();
    (credential, signed)
}

/// Every language of a public text is signed in the clear, and the map gains no `_sd` array, which
/// no reader of the text could take for a language.
#[test]
fn a_public_language_map_is_signed_whole() {
    let map = json!({ "en-IE": "Sand", "se-AL": "Sand" });
    let policy = policy(&[("note_text", Disclosure::Public)], Disclosure::Restricted);

    let (credential, signed) = issued("sdjwtvc-map-public", &policy, &json!({ "note_text": map }));

    assert_eq!(
        signed[super::super::PASSPORT_CLAIM]["productGroupData"]["note_text"],
        map
    );
    for tag in ["en-IE", "se-AL"] {
        assert!(credential.digests_for_claim(tag).is_empty(), "{tag}");
    }
}

/// A withheld text is one disclosure, under its field.
#[test]
fn a_withheld_language_map_is_concealed_whole() {
    let policy = policy(
        &[("note_text", Disclosure::Restricted)],
        Disclosure::Restricted,
    );

    let (credential, signed) = issued(
        "sdjwtvc-map-withheld",
        &policy,
        &json!({ "note_text": { "en-IE": "the-withheld-value" } }),
    );

    assert!(!signed.to_string().contains("the-withheld-value"));
    assert_eq!(credential.digests_for_claim("note_text").len(), 1);
    assert!(credential.digests_for_claim("en-IE").is_empty());
}

/// An object that is not the declared map keeps the class each of its members has: one no schema
/// marks, one spelled like the map, one that holds more than texts, and one in which a rule names a
/// language.
#[test]
fn what_is_not_a_language_map_is_concealed_member_by_member() {
    let open = [
        ("note_text", Disclosure::Public),
        ("noteText", Disclosure::Public),
        ("other", Disclosure::Public),
    ];
    let by_rule = [
        ("note_text", Disclosure::Public),
        ("note_text.en-IE", Disclosure::Restricted),
    ];
    for (name, policy, data) in [
        (
            "sdjwtvc-map-unmarked",
            policy(&open, Disclosure::Restricted),
            json!({ "other": { "en-IE": "the-withheld-value" } }),
        ),
        (
            "sdjwtvc-map-alias",
            policy(&open, Disclosure::Restricted),
            json!({ "noteText": { "en-IE": "the-withheld-value" } }),
        ),
        (
            "sdjwtvc-map-nested",
            policy(&open, Disclosure::Restricted),
            json!({ "note_text": { "en-IE": { "hidden": "the-withheld-value" } } }),
        ),
        (
            "sdjwtvc-map-rule",
            policy(&by_rule, Disclosure::Public),
            json!({ "note_text": { "en-IE": "the-withheld-value", "de-DE": "open" } }),
        ),
    ] {
        let (credential, signed) = issued(name, &policy, &data);

        assert!(
            !signed.to_string().contains("the-withheld-value"),
            "{name}: {signed}"
        );
        assert_eq!(credential.digests_for_claim("en-IE").len(), 1, "{name}");
    }
}

/// A list at the key of a single map, and an object at the key of a list of maps, are not what the
/// schema marked. Their members are concealed, so no text is signed in the clear.
#[test]
fn a_list_and_a_single_map_are_not_signed_as_each_other() {
    let map = json!({ "en-IE": "Sand" });
    let one = vec![Some("note_text".to_owned())];
    let in_a_list = vec![Some("note_text".to_owned()), None];
    let in_the_clear = |name: &str, declared: &Vec<Option<String>>, note: &Value| {
        let mut policy = policy(&[("note_text", Disclosure::Public)], Disclosure::Restricted);
        policy.language_map_paths = BTreeSet::from([declared.clone()]);
        let (_, signed) = issued(name, &policy, &json!({ "note_text": note }));
        signed.to_string().contains("Sand")
    };

    assert!(in_the_clear("sdjwtvc-map-one", &one, &map));
    assert!(in_the_clear("sdjwtvc-map-list", &in_a_list, &json!([map])));
    assert!(!in_the_clear(
        "sdjwtvc-map-one-as-list",
        &one,
        &json!([map])
    ));
    assert!(!in_the_clear("sdjwtvc-map-list-as-one", &in_a_list, &map));
}
