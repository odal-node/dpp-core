//! B-LT validation-data assembly.

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::common::{FAKE_TOKEN, header};

struct TestAuthority;

impl TimestampAuthority for TestAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(FAKE_TOKEN.to_vec())
    }
}

fn b_t_signature() -> JadesSignature {
    prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_timestamp(&[0x42; 64], &TestAuthority)
        .expect("the test authority issues a token")
}

#[test]
fn b_lt_places_timestamp_validation_next_to_sig_tst_and_encodes_der_values() {
    let evidence = JadesLongTermEvidence {
        signature: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x01]],
            crls: vec![vec![0x30, 0x01, 0x02]],
            ocsp_responses: vec![vec![0x30, 0x01, 0x03]],
        },
        signature_timestamp: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x04]],
            crls: Vec::new(),
            ocsp_responses: vec![vec![0x30, 0x01, 0x05]],
        },
    };

    let b_lt = b_t_signature()
        .add_long_term_evidence(evidence)
        .expect("adds validation values");
    let jws: Value = serde_json::from_str(b_lt.as_str()).expect("flattened JWS JSON");
    let components: Vec<Value> = jws["header"]["etsiU"]
        .as_array()
        .expect("etsiU components")
        .iter()
        .map(|component| {
            let encoded = component.as_str().expect("Base64url etsiU component");
            let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(encoded)
                .expect("valid Base64url component");
            serde_json::from_slice(&bytes).expect("etsiU component JSON")
        })
        .collect();
    let base64 = base64::engine::general_purpose::STANDARD;

    assert_eq!(components.len(), 4);
    assert!(components[0]["sigTst"].is_object());
    assert_eq!(
        components[1]["tstVD"],
        json!({
            "xVals": [{"x509Cert": {"val": base64.encode([0x30, 0x01, 0x04])}}],
            "rVals": {
                "ocspVals": [{"val": base64.encode([0x30, 0x01, 0x05])}]
            }
        })
    );
    assert_eq!(
        components[2]["xVals"],
        json!([{"x509Cert": {"val": base64.encode([0x30, 0x01, 0x01])}}])
    );
    assert_eq!(
        components[3]["rVals"],
        json!({
            "crlVals": [{"val": base64.encode([0x30, 0x01, 0x02])}],
            "ocspVals": [{"val": base64.encode([0x30, 0x01, 0x03])}]
        })
    );
    assert_eq!(jws["signature"], super::common::B64.encode([0x42; 64]));
}

#[test]
fn b_lt_refuses_non_b_t_signatures_and_empty_evidence() {
    let evidence = JadesLongTermEvidence {
        signature: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x01]],
            ..JadesValidationValues::default()
        },
        ..JadesLongTermEvidence::default()
    };
    let basic = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble(&[0x42; 64])
        .expect("assembles");
    assert!(matches!(
        basic.add_long_term_evidence(evidence),
        Err(JadesValidationError::RequiresSignatureTimestamp)
    ));

    assert!(matches!(
        b_t_signature().add_long_term_evidence(JadesLongTermEvidence::default()),
        Err(JadesValidationError::EmptyEvidence)
    ));
}

#[test]
fn b_lt_rejects_empty_der_values() {
    let evidence = JadesLongTermEvidence {
        signature_timestamp: JadesValidationValues {
            certificates: vec![Vec::new()],
            ..JadesValidationValues::default()
        },
        ..JadesLongTermEvidence::default()
    };

    assert!(matches!(
        b_t_signature().add_long_term_evidence(evidence),
        Err(JadesValidationError::EmptyValue)
    ));
}
