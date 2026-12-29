//! What the passport's own assessments and signatures give away in a credential: nothing about
//! a concealed field, also when every disclosure is shown.

use serde_json::{Value, json};

use dpp_domain::{PASSPORT_PROOF_FIELDS, ProductGroup};

use super::super::{Issuance, PASSPORT_CLAIM, SdJwtVcError, issue, vct_for};
use super::common::*;
use crate::test_support::temp_store;

#[test]
fn a_credential_carries_no_hash_over_the_data_and_no_note_about_a_concealed_field() {
    let note = |field: &str| json!({"code": "c", "field": field, "message": "m"});
    let mut passport = payload();
    passport["complianceResult"] = json!({
        "complianceStatus": "COMPLIANT",
        "inputHash": "hash-of-everything",
        "receipt": {"inputHash": "hash-of-the-inputs", "rulesetId": "r"},
        "warnings": [note("/stateOfHealthPct"), note("/batteryChemistry")],
    });
    let shown = everything_in_a_credential_of(&passport);
    assert_eq!(
        shown["complianceResult"],
        json!({
            "complianceStatus": "COMPLIANT",
            "receipt": {"rulesetId": "r"},
            "warnings": [note("/batteryChemistry")],
        })
    );
    // The premise: with every disclosure shown, the field itself is there.
    assert_eq!(shown["productGroupData"]["stateOfHealthPct"], 87.5);
}

/// A signature of the passport contains the text it signs. Its class is that of conformity
/// evidence, so an authority would be shown it, and would read the data of a single battery in
/// it, which it may not see.
#[test]
fn a_credential_carries_no_signature_of_the_passport() {
    let mut passport = payload();
    for proof in PASSPORT_PROOF_FIELDS {
        passport[*proof] = json!("header.the-whole-passport.signature");
    }
    let shown = everything_in_a_credential_of(&passport);
    for proof in PASSPORT_PROOF_FIELDS {
        assert!(shown.get(*proof).is_none(), "{proof}");
    }
    assert_eq!(shown["productGroupData"], passport["productGroupData"]);
}

/// A field nobody classified would travel in the clear, for every reader of the credential.
#[test]
fn a_credential_carries_no_field_that_nobody_classified() {
    let mut passport = payload();
    let known = passport["productGroupData"].clone();
    passport["productGroupData"]["unknown"] = json!("secret");
    let shown = everything_in_a_credential_of(&passport);
    assert_eq!(shown["productGroupData"], known);
}

/// The document is refused as it was handed in, also when the member would have been left out.
#[test]
fn a_reserved_member_in_a_part_that_is_left_out_is_refused_too() {
    let mut passport = payload();
    passport["seal"] = json!({"_sd": ["x"]});
    let store = temp_store("sd-jwt-vc-reserved", KEY_ID);
    let vct = vct_for(ProductGroup::Battery, SCHEMA_VERSION);
    let refused = issue(&store, KEY_ID, &passport, &policy(), &issuance(&vct));
    assert_eq!(
        refused.unwrap_err(),
        SdJwtVcError::ReservedMember { name: "_sd" }
    );
}

/// The passport as whoever holds every disclosure of its credential reads it.
fn everything_in_a_credential_of(passport: &Value) -> Value {
    let store = temp_store("sd-jwt-vc-assessments", KEY_ID);
    let vct = vct_for(ProductGroup::Battery, SCHEMA_VERSION);
    let credential = issue(&store, KEY_ID, passport, &policy(), &issuance(&vct)).expect("issued");
    let everything = credential.disclosed_payload().expect("a payload");
    everything[PASSPORT_CLAIM].clone()
}

fn issuance(vct: &str) -> Issuance<'_> {
    Issuance {
        issuer: ISSUER,
        vct,
        issued_at: ISSUED_AT,
        expires_at: Some(EXPIRES_AT),
        not_before: None,
        holder_key: None,
        status: None,
    }
}
