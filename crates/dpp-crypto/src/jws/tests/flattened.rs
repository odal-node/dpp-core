//! Verification and header extraction for flattened JWS JSON Serialization.

use base64::Engine;
use serde_json::{Value, json};

use super::super::verifier::{extract_kid_from_jws, header_refusal, verify_jws};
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

#[test]
fn verifies_flattened_jws_and_extracts_protected_kid() {
    let store = temp_store("flattened-valid", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let jws = signed_flattened(
        &store,
        &json!({"alg": "EdDSA", "kid": "did:example:issuer#key-1"}),
        Some(&json!({"etsiU": [{"sigTst": {"tstTokens": ["dG9rZW4"]}}]})),
    );

    assert!(verify_jws(&jws, &key.public_key()).expect("well-formed flattened JWS"));
    assert!(
        super::super::signer::verify(&store, "flattened", &jws)
            .expect("store-based verification supports flattened JWS")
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

    assert!(verify_jws(&with_unknown, &public).expect("unknown member is ignored"));
    assert_eq!(
        extract_kid_from_jws(&with_unknown).as_deref(),
        Some("key-1")
    );
    assert_eq!(header_refusal(&with_unknown, key.algorithm()), None);

    value["signatures"] = json!([]);
    let general = serde_json::to_string(&value).expect("general JWS JSON");
    assert!(
        !verify_jws(&general, &public).expect("general serialization is refused"),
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
            !verify_jws(&jws, &public).expect("well-formed flattened JWS"),
            "accepted ambiguous or refused headers: {protected} / {unprotected}"
        );
        assert!(
            !super::super::signer::verify(&store, "flattened", &jws)
                .expect("well-formed flattened JWS"),
            "store-based verifier accepted ambiguous or refused headers"
        );
    }
}

#[test]
fn invalid_base64url_payload_is_rejected_even_with_a_valid_signature() {
    let store = temp_store("flattened-invalid-payload", "flattened");
    let key = store.load_key("flattened").expect("load signing key");
    let flattened =
        signed_flattened_with_payload(&store, &json!({"alg": "EdDSA"}), None, "not*base64url");
    let error = verify_jws(&flattened, &key.public_key())
        .expect_err("a signed payload with invalid base64url is malformed");
    assert!(super::super::verifier::is_payload_decode_error(&error));

    let value: Value = serde_json::from_str(&flattened).expect("flattened JSON");
    let compact = format!(
        "{}.{}.{}",
        value["protected"].as_str().expect("protected segment"),
        value["payload"].as_str().expect("payload segment"),
        value["signature"].as_str().expect("signature segment"),
    );
    let error = verify_jws(&compact, &key.public_key())
        .expect_err("a signed payload with invalid base64url is malformed");
    assert!(super::super::verifier::is_payload_decode_error(&error));

    {
        let mut invalid_signature: Value =
            serde_json::from_str(&flattened).expect("flattened JSON");
        invalid_signature["signature"] = Value::String("!".to_owned());
        let invalid_signature = serde_json::to_string(&invalid_signature).expect("flattened JSON");
        let error = verify_jws(&invalid_signature, &key.public_key())
            .expect_err("malformed signature base64 is an error");
        assert!(
            !super::super::verifier::is_payload_decode_error(&error),
            "malformed signature encoding must not be reported as malformed payload encoding"
        );
    }

    let mut invalid_signature: Value = serde_json::from_str(&flattened).expect("flattened JSON");
    invalid_signature["signature"] = Value::String(B64.encode([0u8; 64]));
    let invalid_signature = serde_json::to_string(&invalid_signature).expect("flattened JSON");
    assert!(
        !verify_jws(&invalid_signature, &key.public_key()).expect("bad signature is not an error"),
        "an unauthenticated malformed payload remains a signature refusal"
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
            !verify_jws(&malformed, &public).expect("malformed serialization is a refusal"),
            "accepted malformed flattened serialization: {malformed}"
        );
        assert!(header_refusal(&malformed, key.algorithm()).is_some());
    }
}
