//! End-to-end JAdES signing with Ed25519 and the three NIST ECDSA curves supported by JWS.

use base64::Engine;
use dpp_crypto::jades::{CertificateRef, JadesHeader, JadesUnprotectedHeader, prepare};
use dpp_crypto::jws::verifier::{verify_jws, verify_jws_with_payload};
use dpp_crypto::keystore::KeyEntry;
use serde_json::Value;

const B64URL: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;

fn assert_jades_curve_signs_and_verifies(fixture: &str, algorithm: &str, signature_len: usize) {
    let fixture: Value = serde_json::from_str(fixture).expect("W3C test key fixture is JSON");
    let key = KeyEntry::from_private_jwk(&fixture["secretKeyJwk"])
        .expect("the fixture contains a valid private JWK");
    let public_key = key.public_key();
    assert_eq!(key.algorithm().jose_alg(), algorithm);

    let payload = br#"{"message":"JAdES signing integration"}"#;
    let prepared = prepare(
        &JadesHeader {
            alg: algorithm.to_owned(),
            iat: 1_770_000_000,
            certificate: CertificateRef::thumbprint_of_der(b"test certificate reference"),
            content_type: None,
        },
        payload,
    )
    .expect("prepares the protected header and payload");
    let signing_input = prepared.signing_input().to_vec();
    let raw_signature = key
        .sign(&signing_input)
        .expect("the test key signs the exact JAdES signing input");

    assert_eq!(
        raw_signature.len(),
        signature_len,
        "the JOSE algorithm uses its expected signature width"
    );
    let jades = prepared.clone().assemble(&raw_signature);
    let parts: Vec<_> = jades.as_str().split('.').collect();
    assert_eq!(parts.len(), 3, "B-B JAdES is compact JWS");
    assert_eq!(
        format!("{}.{}", parts[0], parts[1]).as_bytes(),
        signing_input,
        "the assembled protected header and payload are exactly what was signed"
    );
    assert_eq!(
        B64URL.decode(parts[2]).expect("signature is base64url"),
        raw_signature
    );
    let protected: Value = serde_json::from_slice(
        &B64URL
            .decode(parts[0])
            .expect("protected header is base64url"),
    )
    .expect("protected header is JSON");
    assert_eq!(protected["alg"], algorithm);
    assert!(verify_jws(jades.as_str(), &public_key).expect("well-formed JAdES JWS"));

    let flattened = prepared
        .assemble_with_unprotected_header(
            &raw_signature,
            JadesUnprotectedHeader::new(
                "sigTst",
                serde_json::json!({"tstTokens": [B64URL.encode(b"test timestamp token")]}),
            ),
        )
        .expect("serializes flattened JAdES");
    assert_eq!(
        verify_jws_with_payload(flattened.as_str(), &public_key)
            .expect("well-formed flattened JAdES")
            .as_deref(),
        Some(payload.as_slice()),
        "B-T and later JAdES levels must be verifiable from flattened serialization, and \
         verification returns the payload the signature covers"
    );
    assert!(
        !verify_jws(flattened.as_str(), &public_key).expect("a flattened JWS is a refusal"),
        "the verdict-only API withholds its answer from the JSON form"
    );

    let mut changed_payload = payload.to_vec();
    changed_payload[0] ^= 1;
    let tampered = format!(
        "{}.{}.{}",
        parts[0],
        B64URL.encode(&changed_payload),
        parts[2]
    );
    assert!(
        !verify_jws(&tampered, &public_key).expect("tampered token is well-formed JWS"),
        "the signature must bind the JAdES payload"
    );

    let mut tampered_flattened: Value =
        serde_json::from_str(flattened.as_str()).expect("flattened JWS JSON");
    tampered_flattened["payload"] = Value::String(B64URL.encode(changed_payload));
    assert!(
        verify_jws_with_payload(
            &serde_json::to_string(&tampered_flattened).expect("flattened JSON"),
            &public_key
        )
        .expect("tampered flattened JWS is well-formed")
        .is_none(),
        "the signature must bind the flattened JAdES payload"
    );
}

#[test]
fn jades_es256_signs_and_verifies_with_p256() {
    assert_jades_curve_signs_and_verifies(
        include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p256.json"),
        "ES256",
        64,
    );
}

#[test]
fn jades_eddsa_signs_and_verifies_with_ed25519() {
    assert_jades_curve_signs_and_verifies(
        include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-ed25519.json"),
        "EdDSA",
        64,
    );
}

#[test]
fn jades_es384_signs_and_verifies_with_p384() {
    assert_jades_curve_signs_and_verifies(
        include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p384.json"),
        "ES384",
        96,
    );
}

#[test]
fn jades_es512_signs_and_verifies_with_p521() {
    assert_jades_curve_signs_and_verifies(
        include_str!("../src/jws/fixtures/w3c-vc-jose-cose/vm-p521.json"),
        "ES512",
        132,
    );
}
