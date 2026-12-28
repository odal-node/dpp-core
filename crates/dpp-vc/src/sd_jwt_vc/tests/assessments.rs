//! What the passport's own assessments and signatures give away in a credential: nothing about
//! a concealed field, also when every disclosure is shown.

use serde_json::{Value, json};

use dpp_domain::{PASSPORT_PROOF_FIELDS, ProductGroup};

use super::super::{Issuance, PASSPORT_CLAIM, issue, vct_for};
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

/// The passport as whoever holds every disclosure of its credential reads it.
fn everything_in_a_credential_of(passport: &Value) -> Value {
    let store = temp_store("sd-jwt-vc-assessments", KEY_ID);
    let vct = vct_for(ProductGroup::Battery, SCHEMA_VERSION);
    let issuance = Issuance {
        issuer: ISSUER,
        vct: &vct,
        issued_at: ISSUED_AT,
        expires_at: Some(EXPIRES_AT),
        not_before: None,
        holder_key: None,
        status: None,
    };
    let credential = issue(&store, KEY_ID, passport, &policy(), &issuance).expect("issued");
    let everything = credential.disclosed_payload().expect("a payload");
    everything[PASSPORT_CLAIM].clone()
}
