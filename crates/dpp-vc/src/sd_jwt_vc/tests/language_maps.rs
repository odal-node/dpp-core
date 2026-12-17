//! SD-JWT VC issuance tests for language-map disclosure handling.

use base64::Engine;
use serde_json::json;

use dpp_domain::ProductGroup;

use super::super::{PASSPORT_CLAIM, vct_for, verify};
use super::common::*;
use crate::test_support::temp_store;

/// A rule a policy states for a property named like a language tag governs that property, and a
/// tag it says nothing about is an entry of its parent's map.
///
/// The policy is one a caller may supply: `container` is public, `container.en-IE` is
/// restricted, and `seal` is an envelope field that spells `se-AL` once the hyphen is dropped.
/// The restricted child is concealed, so it is in the credential's disclosures and in none of
/// the bytes the issuer signed, and the sibling `se-AL` stays in cleartext as the public map
/// entry it is.
#[test]
fn a_restricted_child_named_like_a_language_tag_is_concealed_and_its_sibling_is_not() {
    use std::collections::HashMap;

    use dpp_domain::Disclosure;
    use dpp_domain::access::ProductGroupAccessPolicy;

    let store = temp_store("sdjwtvc-tag-named-child", KEY_ID);
    let policy = ProductGroupAccessPolicy {
        name: "tag-named-child".into(),
        product_group: "battery".into(),
        field_disclosure: HashMap::from([
            ("container".to_owned(), Disclosure::Public),
            ("container.en-IE".to_owned(), Disclosure::Restricted),
        ]),
        language_map_paths: std::collections::BTreeSet::from(["container".to_owned()]),
        envelope_disclosure: HashMap::from([("seal".to_owned(), Disclosure::Conformity)]),
        default_disclosure: Disclosure::Public,
        public_envelope_fields: Default::default(),
    };
    let payload = json!({
        "id": "018f3a4c-0000-7000-8000-000000000001",
        "productGroup": "battery",
        "schemaVersion": SCHEMA_VERSION,
        "productGroupData": {
            "container": { "en-IE": "the-withheld-value", "se-AL": "the-open-value" }
        },
    });

    let credential = super::super::issue(
        &store,
        KEY_ID,
        &payload,
        &policy,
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

    let signed = String::from_utf8(
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(credential.jwt().split('.').nth(1).unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        !signed.contains("the-withheld-value") && !signed.contains("en-IE"),
        "a restricted child travelled in cleartext under a public parent: {signed}"
    );
    assert!(
        signed.contains("the-open-value") && signed.contains("se-AL"),
        "a tag no rule names is an entry of the public map and stays readable: {signed}"
    );
    assert_eq!(credential.digests_for_claim("en-IE").len(), 1);
    assert!(credential.digests_for_claim("se-AL").is_empty());

    // A holder who reveals nothing shows the verifier the open entry and not the other.
    let presentation = credential.present(&[]).expect("nothing chosen").serialise();
    assert!(!presentation.contains("the-withheld-value"));
    let disclosed = verify(
        &presentation,
        &public_key(&store),
        &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
        now(),
        None,
        VerifyOptions::new(),
    )
    .expect("a presentation with nothing revealed verifies");
    assert_eq!(
        disclosed[PASSPORT_CLAIM]["productGroupData"]["container"],
        json!({ "se-AL": "the-open-value" })
    );
}

#[test]
fn an_unmarked_tag_shaped_child_is_concealed_during_issuance() {
    use std::collections::HashMap;

    use dpp_domain::Disclosure;
    use dpp_domain::access::ProductGroupAccessPolicy;

    let store = temp_store("sdjwtvc-ordinary-tag-key", KEY_ID);
    let policy = ProductGroupAccessPolicy {
        name: "ordinary-tag-key".into(),
        product_group: "battery".into(),
        field_disclosure: HashMap::from([("container".to_owned(), Disclosure::Public)]),
        language_map_paths: Default::default(),
        envelope_disclosure: HashMap::from([("productGroupData".to_owned(), Disclosure::Public)]),
        default_disclosure: Disclosure::Restricted,
        public_envelope_fields: Default::default(),
    };
    let payload = json!({
        "id": "018f3a4c-0000-7000-8000-000000000001",
        "productGroup": "battery",
        "schemaVersion": SCHEMA_VERSION,
        "productGroupData": { "container": { "en-IE": "the-withheld-value" } },
    });

    let credential = super::super::issue(
        &store,
        KEY_ID,
        &payload,
        &policy,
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

    let signed = String::from_utf8(
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(credential.jwt().split('.').nth(1).unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        !signed.contains("the-withheld-value"),
        "the tag-shaped ordinary child travelled in cleartext: {signed}"
    );
    assert_eq!(credential.digests_for_claim("en-IE").len(), 1);
}
