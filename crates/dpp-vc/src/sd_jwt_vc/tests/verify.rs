//! SD-JWT VC issuance and holder presentation.
//!
//! The properties asserted here are the merge gate for this feature, restated
//! against RFC 9901 and revision 19 of the SD-JWT VC draft as read on 2026-09-16.
//! Where the two differ from what was originally sketched, the specification
//! wins and the deviation is named in the test that proves it.
//!
//! Issuer metadata is `issuer_metadata.rs`; the validity window is
//! `validity.rs`.

use base64::Engine;
use serde_json::{Value, json};

use dpp_domain::ProductGroup;
use dpp_domain::access::DocumentScope;

use super::super::{PASSPORT_CLAIM, SdJwtVcError, TYP, vct_for, verify};
use super::common::*;
use crate::test_support::temp_store;

/// The four classes are not a guess — they come from the embedded schema, and
/// this asserts the fixture actually spans them. Without it, a later schema
/// change could reclassify a field and quietly turn the tests below into a
/// weaker test that still passes.
#[test]
fn the_fixture_spans_a_public_and_three_non_public_classes() {
    use dpp_domain::Disclosure;
    let policy = policy();
    let class = |k: &str| policy.disclosure_for_path(&[k], DocumentScope::ProductGroupData);

    assert_eq!(class("batteryChemistry"), Disclosure::Public);
    assert_eq!(class("cathodeMaterial"), Disclosure::Restricted);
    assert_eq!(class("stateOfHealthPct"), Disclosure::Individual);
    assert_eq!(class("testReportResults"), Disclosure::Conformity);
}

#[test]
fn a_passport_issues_as_an_sd_jwt_vc_and_the_full_credential_verifies() {
    let store = temp_store("sdjwtvc-issue", KEY_ID);
    let credential = issued(&store).serialise();

    let disclosed = verify(
        &credential,
        &public_key(&store),
        &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
        now(),
        None,
        VerifyOptions::new(),
    )
    .expect("full credential verifies");

    assert_eq!(disclosed["iss"], json!(ISSUER));
    assert_eq!(
        disclosed["vct"],
        json!("tag:odal-node.io,2026:vct:battery:2.6.0")
    );
    let pgd = disclosed[PASSPORT_CLAIM]["productGroupData"]
        .as_object()
        .unwrap();
    assert_eq!(pgd["cathodeMaterial"], json!(["LiFePO4"]));
    assert_eq!(pgd["stateOfHealthPct"], json!(87.5));
    assert_eq!(pgd["testReportResults"], json!("report-4471"));
}

#[test]
fn the_issuer_signed_jwt_declares_dc_plus_sd_jwt() {
    let store = temp_store("sdjwtvc-typ", KEY_ID);
    let jwt = issued(&store).jwt().to_owned();
    let header: Value = serde_json::from_slice(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(jwt.split('.').next().unwrap())
            .unwrap(),
    )
    .unwrap();

    assert_eq!(header["typ"], json!(TYP));
    assert_eq!(header["typ"], json!("dc+sd-jwt"));
    assert_eq!(header["alg"], json!("EdDSA"));
    // Clause 4.2 recommends a `kid` the issuer metadata can be looked up by.
    assert!(header["kid"].is_string());
}

/// Every non-public claim is concealed, at both scopes and at depth.
#[test]
fn no_non_public_value_appears_anywhere_in_the_signed_payload() {
    let store = temp_store("sdjwtvc-conceal", KEY_ID);
    let jwt = issued(&store).jwt().to_owned();
    let payload_json = String::from_utf8(
        base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(jwt.split('.').nth(1).unwrap())
            .unwrap(),
    )
    .unwrap();

    // Envelope scope: `batchId` is restricted.
    assert!(!payload_json.contains("BATCH-7781"));
    assert!(!payload_json.contains("batchId"));
    // Product-group scope, three classes.
    for needle in [
        "LiFePO4",
        "87.5",
        "report-4471",
        "Do not puncture",
        "cathodeMaterial",
        "stateOfHealthPct",
        "testReportResults",
        "safetyMeasures",
    ] {
        assert!(!payload_json.contains(needle), "{needle} is in the payload");
    }

    // The public ones are still readable without any disclosure.
    assert!(payload_json.contains("LFP"));
    assert!(payload_json.contains("batteryChemistry"));
}

/// The merge gate's core property, over the presentation bytes.
#[test]
fn a_two_of_four_presentation_verifies_and_withholds_the_other_two() {
    let store = temp_store("sdjwtvc-present", KEY_ID);
    let credential = issued(&store);
    let vct = vct_for(ProductGroup::Battery, SCHEMA_VERSION);

    let reveal = digests(&credential, &["cathodeMaterial", "stateOfHealthPct"]);
    let presentation = credential
        .present(&reveal.iter().map(String::as_str).collect::<Vec<_>>())
        .expect("each chosen Disclosure is referenced")
        .serialise();

    let disclosed = verify(
        &presentation,
        &public_key(&store),
        &vct,
        now(),
        None,
        VerifyOptions::new(),
    )
    .expect("presentation verifies");

    let pgd = disclosed[PASSPORT_CLAIM]["productGroupData"]
        .as_object()
        .unwrap();
    assert_eq!(pgd["cathodeMaterial"], json!(["LiFePO4"]));
    assert_eq!(pgd["stateOfHealthPct"], json!(87.5));
    assert!(!pgd.contains_key("testReportResults"));
    assert!(!pgd.contains_key("safetyMeasures"));

    // Asserted over the bytes, not inferred from the construction — including
    // after base64url-decoding every segment of the presentation.
    let decoded: String = presentation
        .split('~')
        .flat_map(|s| s.split('.'))
        .filter_map(|s| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(s)
                .ok()
        })
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .collect::<Vec<_>>()
        .join("|");
    for needle in ["report-4471", "Do not puncture", "BATCH-7781"] {
        assert!(!presentation.contains(needle), "{needle} on the wire");
        assert!(!decoded.contains(needle), "{needle} decodes out");
    }

    // The signature covers the same bytes it covered at issuance — the holder
    // never re-signs, and could not.
    assert_eq!(
        presentation.split('~').next(),
        credential.serialise().split('~').next()
    );
}

/// Withdrawal: the property the frozen signed views cannot give.
///
/// A claim reclassified after issuance is withheld by presenting without its
/// disclosure. No re-signing, and the credential still verifies — which is the
/// whole argument for this feature over re-signing per audience.
#[test]
fn withholding_a_claim_needs_no_new_signature() {
    let store = temp_store("sdjwtvc-withdraw", KEY_ID);
    let credential = issued(&store);
    let vct = vct_for(ProductGroup::Battery, SCHEMA_VERSION);

    let everything = verify(
        &credential.serialise(),
        &public_key(&store),
        &vct,
        now(),
        None,
        VerifyOptions::new(),
    )
    .unwrap();
    assert!(everything[PASSPORT_CLAIM]["productGroupData"]["stateOfHealthPct"].is_number());

    let reveal = digests(&credential, &["cathodeMaterial"]);
    let withheld = credential
        .present(&reveal.iter().map(String::as_str).collect::<Vec<_>>())
        .expect("each chosen Disclosure is referenced")
        .serialise();
    let after = verify(
        &withheld,
        &public_key(&store),
        &vct,
        now(),
        None,
        VerifyOptions::new(),
    )
    .expect("still verifies");
    assert!(
        !after[PASSPORT_CLAIM]["productGroupData"]
            .as_object()
            .unwrap()
            .contains_key("stateOfHealthPct")
    );
}

/// Tampering, corrected against what the mechanism actually does: an unmatched
/// disclosure makes the **whole credential** unreadable, rather than the claim
/// quietly disappearing.
#[test]
fn tampering_with_a_revealed_value_refuses_the_credential() {
    use dpp_crypto::sd_jwt::{Disclosure, SdJwt, SdJwtError};

    let store = temp_store("sdjwtvc-tamper", KEY_ID);
    let credential = issued(&store);
    let original = credential
        .disclosures()
        .iter()
        .find(|d| d.claim_name() == Some("stateOfHealthPct"))
        .expect("state of health is disclosable");

    let forged = Disclosure::with_salt(
        original.salt().to_owned(),
        original
            .claim_name()
            .expect("a property disclosure has a name"),
        json!(12.0),
    )
    .unwrap();
    let tampered = SdJwt::new(credential.jwt().to_owned(), vec![forged]).serialise();

    assert_eq!(
        verify(
            &tampered,
            &public_key(&store),
            &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
            now(),
            None,
            VerifyOptions::new(),
        ),
        Err(SdJwtVcError::SdJwt(SdJwtError::UnusedDisclosures(1)))
    );
}

#[test]
fn a_credential_signed_by_another_key_does_not_verify() {
    let store = temp_store("sdjwtvc-good", KEY_ID);
    let other = temp_store("sdjwtvc-other", KEY_ID);
    let credential = issued(&store).serialise();

    assert_eq!(
        verify(
            &credential,
            &public_key(&other),
            &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
            now(),
            None,
            VerifyOptions::new(),
        ),
        Err(SdJwtVcError::BadSignature)
    );
}

/// The signature is checked before any claim is read, so a forged token never
/// reaches the claim logic.
#[test]
fn a_mutated_signature_is_refused_before_the_claims_are_read() {
    let store = temp_store("sdjwtvc-mutate", KEY_ID);
    let credential = issued(&store).serialise();
    let mut bytes: Vec<char> = credential.chars().collect();
    let sig_start = credential.find('~').unwrap();
    let last_sig_char = credential[..sig_start].rfind(|c: char| c != '.').unwrap();
    bytes[last_sig_char] = if bytes[last_sig_char] == 'A' {
        'B'
    } else {
        'A'
    };
    let mutated: String = bytes.into_iter().collect();

    assert_eq!(
        verify(
            &mutated,
            &public_key(&store),
            &vct_for(ProductGroup::Battery, SCHEMA_VERSION),
            now(),
            None,
            VerifyOptions::new(),
        ),
        Err(SdJwtVcError::BadSignature)
    );
}

#[test]
fn a_credential_of_another_type_is_refused() {
    let store = temp_store("sdjwtvc-vct", KEY_ID);
    let credential = issued(&store).serialise();

    let err = verify(
        &credential,
        &public_key(&store),
        &vct_for(ProductGroup::Battery, "2.5.0"),
        now(),
        None,
        VerifyOptions::new(),
    )
    .unwrap_err();

    assert!(matches!(err, SdJwtVcError::UnexpectedVct { .. }));
}

/// Two issuances of the same passport must not be linkable by their digests.
#[test]
fn two_issuances_of_one_passport_share_no_digest() {
    let store = temp_store("sdjwtvc-relink", KEY_ID);
    let first = issued(&store);
    let second = issued(&store);

    let digests = |c: &dpp_crypto::sd_jwt::SdJwt| -> Vec<String> {
        c.disclosures().iter().map(|d| d.digest()).collect()
    };
    let a = digests(&first);
    let b = digests(&second);
    assert!(
        a.iter().all(|d| !b.contains(d)),
        "a digest repeated across issuances"
    );
    // And the signed tokens therefore differ too.
    assert_ne!(first.jwt(), second.jwt());
}

#[test]
fn a_credential_for_another_audience_is_refused() {
    let store = temp_store("sdjwtvc-audience", KEY_ID);
    let credential = credential_with(&store, &[("aud", json!("https://other.example"))]);

    assert_eq!(
        check_with_options(
            &store,
            &credential,
            now(),
            VerifyOptions::new().for_audience("https://verifier.example"),
        ),
        Err(SdJwtVcError::Audience(
            crate::jose::JoseError::AudienceMismatch {
                audience: Some("https://verifier.example".to_owned())
            }
        ))
    );
}

#[test]
fn the_audience_is_checked_only_when_the_credential_carries_it() {
    let store = temp_store("sdjwtvc-audience-policy", KEY_ID);
    let no_audience = issued(&store).serialise();
    let matching_audience = credential_with(
        &store,
        &[(
            "aud",
            json!(["https://other.example", "https://verifier.example"]),
        )],
    );
    let audience_without_verifier =
        credential_with(&store, &[("aud", json!("https://verifier.example"))]);
    let malformed_audience = credential_with(&store, &[("aud", json!(null))]);

    let with_verifier = VerifyOptions::new().for_audience("https://verifier.example");
    assert!(check_with_options(&store, &no_audience, now(), VerifyOptions::new()).is_ok());
    assert!(check_with_options(&store, &no_audience, now(), with_verifier).is_ok());
    assert!(check_with_options(&store, &matching_audience, now(), with_verifier).is_ok());
    assert_eq!(
        check_with_options(
            &store,
            &audience_without_verifier,
            now(),
            VerifyOptions::new(),
        ),
        Err(SdJwtVcError::Audience(
            crate::jose::JoseError::AudienceMismatch { audience: None }
        ))
    );
    assert_eq!(
        check_with_options(&store, &malformed_audience, now(), with_verifier),
        Err(SdJwtVcError::Audience(
            crate::jose::JoseError::MalformedAudience
        ))
    );
}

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
