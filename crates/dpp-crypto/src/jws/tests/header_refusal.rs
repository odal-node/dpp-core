//! [`header_refusal`]: each reason a protected header is refused, and the cases it is
//! not.
//!
//! A header is built by hand and wrapped in a token whose other segments do not
//! matter, because only the first segment is read. Each refusal is paired with the
//! control that is not refused, so a refusal cannot be a flaw in the construction.
//! The last test ties the function to [`verify_jws`]: every token this function
//! refuses carries the same [`HeaderRefusal`] in `JwsError`, even with a genuine
//! signature.

use base64::Engine;
use serde_json::{Value, json};

use super::super::algorithm::KeyAlgorithm;
use super::super::error::JwsError;
use super::super::header_refusal::HeaderRefusal;
use super::super::verifier::{header_refusal, verify_jws};
use crate::test_support::temp_store;

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// A compact JWS whose protected header is `header` and whose payload and signature
/// are placeholders.
fn token(header: &Value) -> String {
    format!(
        "{}.{}.{}",
        B64.encode(serde_json::to_vec(header).expect("serialises")),
        B64.encode(b"{}"),
        B64.encode([0u8; 64]),
    )
}

#[test]
fn a_header_naming_the_keys_algorithm_is_not_refused() {
    let cases = [
        (KeyAlgorithm::Ed25519, "EdDSA"),
        (KeyAlgorithm::Ed25519, "Ed25519"),
        (KeyAlgorithm::EcdsaP256, "ES256"),
        (KeyAlgorithm::EcdsaP384, "ES384"),
        (KeyAlgorithm::EcdsaP521, "ES512"),
    ];
    for (algorithm, alg) in cases {
        assert_eq!(
            header_refusal(&token(&json!({"alg": alg})), algorithm),
            None,
            "{alg}"
        );
    }
}

#[test]
fn an_unknown_member_is_not_a_refusal() {
    let header = json!({"alg": "ES256", "kid": "k", "typ": "vc+jwt", "x": 1, "b64": true});
    assert_eq!(
        header_refusal(&token(&header), KeyAlgorithm::EcdsaP256),
        None
    );
}

#[test]
fn unsupported_unencoded_payload_option_is_a_refusal() {
    assert_eq!(
        header_refusal(
            &token(&json!({"alg": "ES256", "b64": false})),
            KeyAlgorithm::EcdsaP256
        ),
        Some(HeaderRefusal::UnsupportedParameter {
            name: "b64".to_owned()
        })
    );
}

#[test]
fn an_unreadable_header_is_unreadable() {
    let not_an_object = [
        B64.encode(b"[\"alg\"]"),
        B64.encode(b"\"ES256\""),
        B64.encode(b"null"),
        B64.encode(b"not json"),
        B64.encode(b""),
    ];
    for segment in not_an_object {
        let jws = format!("{segment}.e30.AA");
        assert_eq!(
            header_refusal(&jws, KeyAlgorithm::EcdsaP256),
            Some(HeaderRefusal::Unreadable),
            "{segment}"
        );
    }
    for jws in ["", ".", "!!!.e30.AA", "{\"alg\":\"ES256\"}.e30.AA"] {
        assert_eq!(
            header_refusal(jws, KeyAlgorithm::EcdsaP256),
            Some(HeaderRefusal::Unreadable),
            "{jws:?}"
        );
    }
}

#[test]
fn every_shape_of_crit_is_critical() {
    for crit in [
        json!([]),
        json!(["b64"]),
        json!(["alg"]),
        json!("b64"),
        json!({}),
        json!(null),
    ] {
        let header = json!({"alg": "ES256", "crit": crit, "b64": false});
        assert_eq!(
            header_refusal(&token(&header), KeyAlgorithm::EcdsaP256),
            Some(HeaderRefusal::Critical),
            "crit: {crit}"
        );
    }
}

/// `crit` is read before `alg`, so a token that is wrong in both ways is reported as
/// the `crit` it carries.
#[test]
fn crit_is_reported_before_a_wrong_algorithm() {
    let header = json!({"alg": "none", "crit": ["b64"]});
    assert_eq!(
        header_refusal(&token(&header), KeyAlgorithm::EcdsaP256),
        Some(HeaderRefusal::Critical)
    );
}

#[test]
fn another_algorithm_is_refused_with_what_the_header_said() {
    let header = json!({"alg": "ES384"});
    assert_eq!(
        header_refusal(&token(&header), KeyAlgorithm::EcdsaP256),
        Some(HeaderRefusal::Algorithm {
            found: Some("ES384".to_owned())
        })
    );
    let none = json!({"alg": "none"});
    assert_eq!(
        header_refusal(&token(&none), KeyAlgorithm::Ed25519),
        Some(HeaderRefusal::Algorithm {
            found: Some("none".to_owned())
        })
    );
}

#[test]
fn an_absent_or_non_string_algorithm_is_refused_with_nothing_found() {
    for header in [
        json!({}),
        json!({"kid": "k"}),
        json!({"alg": 256}),
        json!({"alg": null}),
    ] {
        assert_eq!(
            header_refusal(&token(&header), KeyAlgorithm::EcdsaP256),
            Some(HeaderRefusal::Algorithm { found: None }),
            "{header}"
        );
    }
}

/// A genuine signature over a refused header carries the same reason from both helpers.
#[test]
fn verify_jws_returns_the_header_refusal() {
    let store = temp_store("header-refusal", "k");
    let key = store.load_key("k").expect("load key");
    let public = key.public_key();
    let sign = |header: &Value| {
        let input = format!(
            "{}.{}",
            B64.encode(serde_json::to_vec(header).expect("serialises")),
            B64.encode(b"{}")
        );
        format!(
            "{input}.{}",
            B64.encode(key.sign(input.as_bytes()).expect("an unrevoked key signs"))
        )
    };

    for (header, expected) in [
        (json!({"alg": "EdDSA"}), None),
        (
            json!({"alg": "EdDSA", "crit": ["x"], "x": 1}),
            Some(HeaderRefusal::Critical),
        ),
        (
            json!({"alg": "ES256"}),
            Some(HeaderRefusal::Algorithm {
                found: Some("ES256".to_owned()),
            }),
        ),
        (
            json!({"alg": "none"}),
            Some(HeaderRefusal::Algorithm {
                found: Some("none".to_owned()),
            }),
        ),
        (json!({}), Some(HeaderRefusal::Algorithm { found: None })),
    ] {
        let jws = sign(&header);
        assert_eq!(
            header_refusal(&jws, public.algorithm()),
            expected.clone(),
            "{header}"
        );
        match (expected, verify_jws(&jws, &public)) {
            (None, Ok(())) => {}
            (Some(expected), Err(JwsError::HeaderRefused(actual))) => {
                assert_eq!(actual, expected, "{header}");
            }
            (expected, actual) => panic!("expected {expected:?}, got {actual:?}: {header}"),
        }
    }
}

/// The allow-list, name by name: what may stand in a header's `alg` at all.
#[test]
fn only_the_listed_algorithms_are_allowed() {
    use super::super::algorithm::is_allowed_alg;

    for allowed in ["EdDSA", "Ed25519", "ES256", "ES384", "ES512"] {
        assert!(is_allowed_alg(allowed), "{allowed}");
    }
    for refused in [
        "none", "", "HS256", "RS256", "PS256", "ES256K", "eddsa", "Ed448",
    ] {
        assert!(!is_allowed_alg(refused), "{refused}");
    }
}
