//! B-T timestamp acquisition and unprotected-header serialization.

use std::cell::RefCell;

use base64::Engine;
use ed25519_dalek::{Signer, Verifier};
use serde_json::{Value, json};

use super::super::*;
use super::common::*;

struct TestAuthority {
    token: Vec<u8>,
    received: RefCell<Option<Vec<u8>>>,
}

impl TimestampAuthority for TestAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, signature_value_base64url: &[u8]) -> Result<Vec<u8>, Self::Error> {
        *self.received.borrow_mut() = Some(signature_value_base64url.to_vec());
        Ok(self.token.clone())
    }
}

#[test]
fn b_t_timestamps_the_base64url_signature_and_uses_etsi_unsigned_components() {
    let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let prepared = prepare(&header(), b"payload").expect("prepares");
    let signature = key.sign(prepared.signing_input());
    let signature_bytes = signature.to_bytes();
    let authority = TestAuthority {
        token: vec![0x30, 0x03, 0x01, 0x01, 0xff],
        received: RefCell::new(None),
    };

    let jades = prepared
        .assemble_with_timestamp(&signature_bytes, &authority)
        .expect("the test authority returns a token");
    let jws: Value = serde_json::from_str(jades.as_str()).expect("flattened JWS JSON");
    let encoded_signature = B64.encode(signature_bytes);
    let encoded_component = jws["header"]["etsiU"][0]
        .as_str()
        .expect("default `etsiU` entries use Base64url");
    let component: Value = serde_json::from_slice(
        &B64.decode(encoded_component)
            .expect("decodes Base64url `etsiU` entry"),
    )
    .expect("decodes JSON `etsiU` entry");

    assert_eq!(
        authority.received.borrow().as_deref(),
        Some(encoded_signature.as_bytes()),
        "ETSI clause 5.3.4 timestamps the base64url signature value"
    );
    assert_eq!(jws["signature"], encoded_signature);
    assert_eq!(
        component["sigTst"]["tstTokens"][0]["val"],
        base64::engine::general_purpose::STANDARD.encode(&authority.token),
        "the RFC 3161 DER token is base64 in tstToken.val"
    );
    assert_eq!(
        component["sigTst"]["tstTokens"].as_array().map(Vec::len),
        Some(1),
        "one token is present in the B-T sigTst container"
    );

    let signing_input = format!(
        "{}.{}",
        jws["protected"].as_str().unwrap(),
        jws["payload"].as_str().unwrap()
    );
    key.verifying_key()
        .verify(
            signing_input.as_bytes(),
            &ed25519_dalek::Signature::from_bytes(&signature_bytes),
        )
        .expect("adding the unprotected timestamp does not change the JWS signing input");
}

#[test]
fn unprotected_components_preserve_order_and_allow_repeated_names() {
    let mut unprotected =
        JadesUnprotectedHeader::new("sigTst", json!({"tstTokens": [{"val": "AA=="}]}));
    unprotected.push("xVals", json!(["certificate"]));
    unprotected.push("arcTst", json!({"tstTokens": [{"val": "AQ=="}]}));
    unprotected.push("arcTst", json!({"tstTokens": [{"val": "Ag=="}]}));

    let serialized = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_unprotected_header(&[0; 64], unprotected)
        .expect("serializes");
    let jws: Value = serde_json::from_str(serialized.as_str()).expect("flattened JWS JSON");
    let components = jws["header"]["etsiU"].as_array().expect("etsiU array");
    assert_eq!(components.len(), 4);
    assert!(components[0]["sigTst"].is_object());
    assert_eq!(components[1]["xVals"], json!(["certificate"]));
    assert!(components[2]["arcTst"].is_object());
    assert_eq!(components[3]["arcTst"]["tstTokens"][0]["val"], "Ag==");
}

struct EmptyAuthority;

impl TimestampAuthority for EmptyAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(Vec::new())
    }
}

struct FailedAuthority;

impl TimestampAuthority for FailedAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Err(std::io::Error::other("service unavailable"))
    }
}

#[test]
fn empty_tokens_and_port_failures_are_reported() {
    assert!(matches!(
        prepare(&header(), b"payload")
            .expect("prepares")
            .assemble_with_timestamp(&[0; 64], &EmptyAuthority),
        Err(JadesTimestampError::EmptyToken)
    ));

    let error = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_timestamp(&[0; 64], &FailedAuthority)
        .expect_err("the port failure is propagated");
    assert!(matches!(
        error,
        JadesTimestampError::Authority(error) if error.to_string() == "service unavailable"
    ));
}
