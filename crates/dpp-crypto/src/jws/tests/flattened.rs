//! Verification and header extraction for flattened JWS JSON Serialization.
//!
//! Flattened JWS is verified through `verify_jws_with_payload`, which returns the bytes the
//! signature covers. `verify_jws`, whose callers read the payload out of the string they
//! passed in, refuses the form: the tests at the bottom hold it to that.

use base64::Engine;
use serde_json::{Value, json};

use super::super::PublicKey;
use super::super::error::{JwsError, SignatureLengthError};
use super::super::verifier::{
    extract_kid_from_jws, header_refusal, verify_jws, verify_jws_with_payload,
};
use crate::test_support::temp_store;

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;

fn signed_flattened(
    store: &crate::keystore::KeyStore,
    protected: &Value,
    unprotected: Option<&Value>,
) -> String {
    let payload = B64.encode(br#"{"message":"flattened JWS"}"#);
    signed_flattened_with_payload(store, protected, unprotected, &payload)
}

fn signed_flattened_with_payload(
    store: &crate::keystore::KeyStore,
    protected: &Value,
    unprotected: Option<&Value>,
    payload: &str,
) -> String {
    let protected = B64.encode(serde_json::to_vec(protected).expect("protected JSON"));
    let signing_input = format!("{protected}.{payload}");
    let key = store.load_key("flattened").expect("load signing key");
    let signature = B64.encode(
        key.sign(signing_input.as_bytes())
            .expect("signing succeeds"),
    );
    let mut flattened = json!({
        "protected": protected,
        "payload": payload,
        "signature": signature,
    });
    if let Some(unprotected) = unprotected {
        flattened["header"] = unprotected.clone();
    }
    serde_json::to_string(&flattened).expect("flattened serialization")
}

/// The authenticated payload, or `None` for a refusal; a malformed token is a test failure.
fn authenticated(jws: &str, key: &PublicKey) -> Option<Vec<u8>> {
    match verify_jws_with_payload(jws, key) {
        Ok(payload) => Some(payload),
        Err(
            JwsError::MalformedCompact
            | JwsError::MalformedFlattened
            | JwsError::HeaderRefused(_)
            | JwsError::SignatureDoesNotVerify,
        ) => None,
        Err(error) => panic!("well-formed flattened JWS expected: {error}"),
    }
}

#[test]
fn verifies_flattened_jws_and_extracts_protected_kid() {
    let store = temp_store("flattened-valid", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let jws = signed_flattened(
        &store,
        &json!({"alg": "EdDSA", "kid": "did:example:issuer#key-1"}),
        Some(&json!({"etsiU": [{"sigTst": {"tstTokens": ["dG9rZW4"]}}]})),
    );

    assert_eq!(
        authenticated(&jws, &key.public_key()).as_deref(),
        Some(br#"{"message":"flattened JWS"}"#.as_slice()),
        "the verifier returns the signed payload bytes"
    );
    assert_eq!(
        extract_kid_from_jws(&jws).as_deref(),
        Some("did:example:issuer#key-1")
    );
    assert_eq!(header_refusal(&jws, key.algorithm()), None);
}

#[test]
fn ignores_unknown_flattened_members_but_rejects_general_serialization() {
    let store = temp_store("flattened-unknown-member", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let public = key.public_key();
    let valid = signed_flattened(&store, &json!({"alg": "EdDSA", "kid": "key-1"}), None);
    let mut value: Value = serde_json::from_str(&valid).expect("flattened JSON");
    value["unknown"] = json!(true);
    let with_unknown = serde_json::to_string(&value).expect("flattened JSON");

    assert!(
        authenticated(&with_unknown, &public).is_some(),
        "an unknown top-level member is ignored (RFC 7515 clause 7.2.2)"
    );
    assert_eq!(
        extract_kid_from_jws(&with_unknown).as_deref(),
        Some("key-1")
    );
    assert_eq!(header_refusal(&with_unknown, key.algorithm()), None);

    value["signatures"] = json!([]);
    let general = serde_json::to_string(&value).expect("general JWS JSON");
    assert!(
        authenticated(&general, &public).is_none(),
        "the flattened verifier must not treat general JWS serialization as flattened"
    );
}

#[test]
fn flattened_header_refusals_and_parameter_collisions_are_rejected() {
    let store = temp_store("flattened-refusal", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let public = key.public_key();

    for (protected, unprotected) in [
        (json!({"alg": "EdDSA", "crit": ["x"], "x": true}), json!({})),
        (json!({"alg": "none"}), json!({})),
        (json!({"alg": "EdDSA"}), json!({"alg": "EdDSA"})),
        (json!({"alg": "EdDSA"}), json!({"crit": ["x"], "x": true})),
        (json!({"alg": "EdDSA"}), json!({"b64": true})),
        (json!({"alg": "EdDSA"}), json!({"b64": false})),
        (json!({"alg": "EdDSA", "b64": false}), json!({})),
        (
            json!({"alg": "EdDSA", "kid": "protected"}),
            json!({"kid": "unprotected"}),
        ),
    ] {
        let jws = signed_flattened(&store, &protected, Some(&unprotected));
        assert!(
            authenticated(&jws, &public).is_none(),
            "accepted ambiguous or refused headers: {protected} / {unprotected}"
        );
    }
}

#[test]
fn invalid_base64url_payload_is_rejected_even_with_a_valid_signature() {
    let store = temp_store("flattened-invalid-payload", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let flattened =
        signed_flattened_with_payload(&store, &json!({"alg": "EdDSA"}), None, "not*base64url");
    assert_eq!(
        verify_jws_with_payload(&flattened, &key.public_key()),
        Err(JwsError::BadPayload),
        "a signed payload with invalid base64url is malformed"
    );

    let value: Value = serde_json::from_str(&flattened).expect("flattened JSON");
    let compact = format!(
        "{}.{}.{}",
        value["protected"].as_str().expect("protected segment"),
        value["payload"].as_str().expect("payload segment"),
        value["signature"].as_str().expect("signature segment"),
    );
    assert_eq!(
        verify_jws(&compact, &key.public_key()),
        Err(JwsError::BadPayload),
        "a signed payload with invalid base64url is malformed"
    );

    {
        let mut invalid_signature: Value =
            serde_json::from_str(&flattened).expect("flattened JSON");
        invalid_signature["signature"] = Value::String("!".to_owned());
        let invalid_signature = serde_json::to_string(&invalid_signature).expect("flattened JSON");
        assert_eq!(
            verify_jws_with_payload(&invalid_signature, &key.public_key()),
            Err(JwsError::BadBase64),
            "malformed signature encoding must not be reported as malformed payload encoding"
        );
    }

    let mut invalid_signature: Value = serde_json::from_str(&flattened).expect("flattened JSON");
    invalid_signature["signature"] = Value::String(B64.encode([0u8; 64]));
    let invalid_signature = serde_json::to_string(&invalid_signature).expect("flattened JSON");
    assert!(
        authenticated(&invalid_signature, &key.public_key()).is_none(),
        "an unauthenticated malformed payload remains a signature refusal"
    );
}

#[test]
fn wrong_length_flattened_signature_is_an_error_and_not_a_refusal() {
    let store = temp_store("flattened-short-signature", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let mut value: Value =
        serde_json::from_str(&signed_flattened(&store, &json!({"alg": "EdDSA"}), None))
            .expect("flattened JSON");
    value["signature"] = Value::String(B64.encode([0u8; 63]));
    let short = serde_json::to_string(&value).expect("flattened JSON");

    assert!(
        matches!(
            verify_jws_with_payload(&short, &key.public_key()),
            Err(JwsError::SignatureLength(SignatureLengthError {
                actual: 63,
                ..
            }))
        ),
        "a signature of the wrong length is not a signature"
    );
}

#[test]
fn malformed_flattened_json_and_duplicate_header_names_are_rejected() {
    let store = temp_store("flattened-malformed", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let public = key.public_key();

    let valid = signed_flattened(&store, &json!({"alg": "EdDSA"}), None);
    let value: Value = serde_json::from_str(&valid).expect("valid JSON");
    for malformed in [
        "{}".to_owned(),
        valid.replace("\"payload\":", "\"payload\": null, \"payload\":"),
        {
            let protected = B64.encode(br#"{"alg":"EdDSA","alg":"none"}"#);
            let mut value = value.clone();
            value["protected"] = Value::String(protected);
            serde_json::to_string(&value).expect("JSON")
        },
        {
            let with_header = signed_flattened(
                &store,
                &json!({"alg": "EdDSA"}),
                Some(&json!({"kid": "key-1"})),
            );
            with_header.replace(
                "\"header\":{\"kid\":\"key-1\"}",
                "\"header\":{\"kid\":\"key-1\",\"kid\":\"key-2\"}",
            )
        },
    ] {
        assert!(
            authenticated(&malformed, &public).is_none(),
            "accepted malformed flattened serialization: {malformed}"
        );
        assert!(header_refusal(&malformed, key.algorithm()).is_some());
    }
}

/// The reason `verify_jws` refuses the form. A caller that reads the payload out of the
/// string it verified, as `LocalIdentityService` and the snapshot check once did, is handed a
/// string in which an unsigned member can carry `.<base64url>.`. Signed over payload A, the
/// token below also reads, split on `.`, as a token over payload B.
#[test]
fn verify_jws_withholds_its_verdict_from_a_flattened_jws() {
    let store = temp_store("flattened-bool-api", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let public = key.public_key();

    let forged_payload = B64.encode(br#"{"validUntil":"2999-01-01T00:00:00Z"}"#);
    let jws = signed_flattened(
        &store,
        &json!({"alg": "EdDSA"}),
        Some(&json!({"x": format!(".{forged_payload}.")})),
    );

    assert_eq!(
        jws.split('.').nth(1),
        Some(forged_payload.as_str()),
        "the construction reads as payload B when split on dots, which is the point of the test"
    );
    assert_eq!(
        verify_jws(&jws, &public),
        Err(JwsError::JsonSerialization),
        "a verdict without the payload would let the caller act on the text it holds"
    );
    assert_eq!(
        authenticated(&jws, &public).as_deref(),
        Some(br#"{"message":"flattened JWS"}"#.as_slice()),
        "the payload that verification returns is the signed one, not the dotted text"
    );
    assert!(
        !super::super::signer::verify(&store, "flattened", &jws)
            .expect("the store-based verdict is withheld as well"),
    );
}

/// Whitespace before the opening brace is still JSON, and is not a compact JWS.
#[test]
fn leading_whitespace_does_not_turn_flattened_json_into_compact() {
    let store = temp_store("flattened-leading-space", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let jws = format!(
        "  \n{}",
        signed_flattened(&store, &json!({"alg": "EdDSA"}), None)
    );

    assert_eq!(
        verify_jws(&jws, &key.public_key()),
        Err(JwsError::JsonSerialization)
    );
    assert!(authenticated(&jws, &key.public_key()).is_some());
}
