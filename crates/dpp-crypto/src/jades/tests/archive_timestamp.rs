//! B-LTA archive time-stamping and renewal.

use std::cell::RefCell;

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::common::header;

struct TestAuthority {
    inputs: RefCell<Vec<Vec<u8>>>,
}

impl ArchiveTimestampAuthority for TestAuthority {
    type Error = std::io::Error;

    fn timestamp_archive(&self, archive_imprint_input: &[u8]) -> Result<Vec<u8>, Self::Error> {
        self.inputs
            .borrow_mut()
            .push(archive_imprint_input.to_vec());
        Ok(vec![0x30, 0x03, 0x01, 0x01, 0xff])
    }
}

struct SignatureAuthority;

impl TimestampAuthority for SignatureAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(vec![0x30, 0x03, 0x01, 0x01, 0xff])
    }
}

fn b_lt_signature(payload: &[u8]) -> JadesSignature {
    b_lt_signature_with_encoding(payload, EtsiUEncoding::ClearJson)
}

fn b_lt_signature_with_encoding(payload: &[u8], encoding: EtsiUEncoding) -> JadesSignature {
    let b_t = prepare(&header(), payload)
        .expect("prepares")
        .assemble_with_timestamp_with_encoding(&[0x42; 64], &SignatureAuthority, encoding)
        .expect("the test TSA returns a signature time-stamp");
    b_t.add_long_term_evidence(JadesLongTermEvidence {
        signature: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x01]],
            ..JadesValidationValues::default()
        },
        signature_timestamp: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x04]],
            ..JadesValidationValues::default()
        },
    })
    .expect("adds B-LT validation values")
}

#[test]
fn archive_imprint_is_payload_protected_signature_then_jcs_components() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archive = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("the archive authority issues a token");
    let jws: Value = serde_json::from_str(archive.as_str()).expect("flattened JWS JSON");
    let components = jws["header"]["etsiU"].as_array().expect("etsiU components");
    let imprint = authority.inputs.borrow();
    let imprint = std::str::from_utf8(&imprint[0]).expect("imprint contains JSON and ASCII");
    let expected = format!(
        "{}.{}.{}.{{\"sigTst\":{{\"tstTokens\":[{{\"val\":\"MAMBAf8=\"}}]}}}}\
         {{\"tstVD\":{{\"xVals\":[{{\"x509Cert\":{{\"val\":\"MAEE\"}}}}]}}}}\
         {{\"xVals\":[{{\"x509Cert\":{{\"val\":\"MAEB\"}}}}]}}",
        jws["payload"].as_str().expect("payload segment"),
        jws["protected"].as_str().expect("protected segment"),
        jws["signature"].as_str().expect("signature segment"),
    );

    assert_eq!(imprint, expected);
    assert_eq!(components.len(), 4);
    assert_eq!(
        components[3]["arcTst"]["canonAlg"],
        "https://www.rfc-editor.org/rfc/rfc8785"
    );
    assert_eq!(
        components[3]["arcTst"]["tstTokens"][0]["val"],
        base64::engine::general_purpose::STANDARD.encode([0x30, 0x03, 0x01, 0x01, 0xff])
    );
}

#[test]
fn base64url_archive_imprint_covers_the_encoded_etsi_u_components() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let b_t = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_timestamp_with_encoding(
            &[0x42; 64],
            &SignatureAuthority,
            EtsiUEncoding::Base64Url,
        )
        .expect("adds a Base64url-encoded sigTst");
    let b_lt = b_t
        .add_long_term_evidence(JadesLongTermEvidence {
            signature: JadesValidationValues {
                certificates: vec![vec![0x30, 0x01, 0x01]],
                ..JadesValidationValues::default()
            },
            signature_timestamp: JadesValidationValues::default(),
        })
        .expect("adds Base64url-encoded B-LT values");
    let archived = b_lt
        .add_archive_timestamp(&authority)
        .expect("the archive authority issues a token");
    let jws: Value = serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let components = jws["header"]["etsiU"].as_array().expect("etsiU components");
    let encoded_components: Vec<&str> = components
        .iter()
        .map(|component| component.as_str().expect("Base64url etsiU entry"))
        .collect();
    let expected_input = format!(
        "{}.{}.{}.{}{}",
        jws["payload"].as_str().expect("payload segment"),
        jws["protected"].as_str().expect("protected segment"),
        jws["signature"].as_str().expect("signature segment"),
        encoded_components[0],
        encoded_components[1],
    );

    assert_eq!(components.len(), 3);
    assert_eq!(
        std::str::from_utf8(&authority.inputs.borrow()[0]).expect("ASCII imprint"),
        expected_input
    );
    let decoded_archive: Value = serde_json::from_slice(
        &base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(encoded_components[2])
            .expect("archive component is Base64url"),
    )
    .expect("archive component JSON");
    assert!(decoded_archive["arcTst"].get("canonAlg").is_none());
    assert_eq!(
        decoded_archive["arcTst"]["tstTokens"][0]["val"],
        base64::engine::general_purpose::STANDARD.encode([0x30, 0x03, 0x01, 0x01, 0xff])
    );
}

#[test]
fn invalid_archive_timestamp_validation_is_rejected_before_calling_authority() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let invalid_validation = JadesValidationValues {
        certificates: vec![Vec::new()],
        ..JadesValidationValues::default()
    };

    let error = b_lt_signature(b"payload")
        .add_archive_timestamp_with_validation(invalid_validation, &authority)
        .expect_err("empty validation values are rejected");

    assert!(matches!(
        error,
        JadesArchiveTimestampError::Validation(JadesValidationError::EmptyValue)
    ));
    assert!(
        authority.inputs.borrow().is_empty(),
        "invalid archive validation values must not consume a TSA request"
    );
}

#[test]
fn invalid_renewal_timestamp_validation_is_rejected_before_calling_authority() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("initial archive time-stamp");
    let invalid_validation = JadesValidationValues {
        certificates: vec![Vec::new()],
        ..JadesValidationValues::default()
    };

    let error = archived
        .renew_archive_timestamp_with_validation(
            JadesValidationValues::default(),
            invalid_validation,
            &authority,
        )
        .expect_err("empty validation values are rejected");

    assert!(matches!(
        error,
        JadesArchiveTimestampError::Validation(JadesValidationError::EmptyValue)
    ));
    assert_eq!(
        authority.inputs.borrow().len(),
        1,
        "the initial TSA request is the only one made"
    );
}

#[test]
fn archive_renewal_appends_evidence_without_changing_the_previous_prefix() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let first = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("the first archive token is issued");
    let first_jws: Value = serde_json::from_str(first.as_str()).expect("first JWS JSON");
    let first_components = first_jws["header"]["etsiU"]
        .as_array()
        .expect("first etsiU");

    let renewed = first
        .renew_archive_timestamp(
            JadesValidationValues {
                ocsp_responses: vec![vec![0x30, 0x01, 0x06]],
                ..JadesValidationValues::default()
            },
            &authority,
        )
        .expect("the later archive token is issued");
    let renewed_jws: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let renewed_components = renewed_jws["header"]["etsiU"]
        .as_array()
        .expect("renewed etsiU");
    let inputs = authority.inputs.borrow();

    assert_eq!(inputs.len(), 2);
    assert_eq!(
        &renewed_components[..first_components.len()],
        first_components
    );
    assert_eq!(
        renewed_components[4]["anyValData"]["rVals"]["ocspVals"][0]["val"],
        "MAEG"
    );
    assert!(renewed_components[5]["arcTst"].is_object());

    let expected_second_imprint = format!(
        concat!(
            "{}.{}.{}.{{\"sigTst\":{{\"tstTokens\":[{{\"val\":\"MAMBAf8=\"}}]}}}}",
            "{{\"tstVD\":{{\"xVals\":[{{\"x509Cert\":{{\"val\":\"MAEE\"}}}}]}}}}",
            "{{\"xVals\":[{{\"x509Cert\":{{\"val\":\"MAEB\"}}}}]}}",
            "{{\"arcTst\":{{\"canonAlg\":\"https://www.rfc-editor.org/rfc/rfc8785\",\"tstTokens\":[{{\"val\":\"MAMBAf8=\"}}]}}}}",
            "{{\"anyValData\":{{\"rVals\":{{\"ocspVals\":[{{\"val\":\"MAEG\"}}]}}}}}}"
        ),
        renewed_jws["payload"].as_str().expect("payload segment"),
        renewed_jws["protected"]
            .as_str()
            .expect("protected segment"),
        renewed_jws["signature"]
            .as_str()
            .expect("signature segment"),
    );
    assert_eq!(
        std::str::from_utf8(&inputs[1]).expect("imprint contains JSON and ASCII"),
        expected_second_imprint
    );
}

#[test]
fn restored_base64url_b_lta_preserves_encoded_components_during_renewal() {
    let initial_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature_with_encoding(b"payload", EtsiUEncoding::Base64Url)
        .add_archive_timestamp(&initial_authority)
        .expect("the archive authority issues a token");
    let mut serialization: Value =
        serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let components = serialization["header"]["etsiU"]
        .as_array_mut()
        .expect("etsiU components");
    let encoded = components[0].as_str().expect("encoded first component");
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(encoded)
        .expect("valid Base64url component");
    let decoded: Value = serde_json::from_slice(&decoded).expect("component JSON");
    let with_whitespace = format!(" {} \n", serde_json::to_string(&decoded).expect("JSON"));
    components[0] = json!(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(with_whitespace));
    let serialized = serde_json::to_string(&serialization).expect("flattened JWS JSON");

    let restored = JadesSignature::restore_archived(&serialized).expect("restores B-LTA");
    assert_eq!(restored.as_str(), serialized);

    let renewal_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let renewed = restored
        .renew_archive_timestamp(JadesValidationValues::default(), &renewal_authority)
        .expect("renews restored B-LTA");
    let original_components = serialization["header"]["etsiU"]
        .as_array()
        .expect("original etsiU");
    let mut expected_input = format!(
        "{}.{}.{}.",
        serialization["payload"].as_str().expect("payload"),
        serialization["protected"].as_str().expect("protected"),
        serialization["signature"].as_str().expect("signature"),
    );
    for component in original_components {
        expected_input.push_str(component.as_str().expect("encoded component"));
    }
    assert_eq!(
        renewal_authority.inputs.borrow()[0],
        expected_input.as_bytes(),
        "renewal uses the exact Base64url component strings that were restored"
    );
    let renewed: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let renewed_components = renewed["header"]["etsiU"]
        .as_array()
        .expect("renewed etsiU");
    assert_eq!(
        &renewed_components[..original_components.len()],
        original_components
    );
}

#[test]
fn restored_b_lta_accepts_any_val_data_as_long_term_evidence() {
    let initial_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&initial_authority)
        .expect("the archive authority issues a token");
    let mut serialization: Value =
        serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let components = serialization["header"]["etsiU"]
        .as_array_mut()
        .expect("etsiU components");
    let signature_timestamp = components
        .iter()
        .find(|component| component.get("sigTst").is_some())
        .expect("signature time-stamp component")
        .clone();
    let archive_timestamp = components
        .iter()
        .find(|component| component.get("arcTst").is_some())
        .expect("archive time-stamp component")
        .clone();
    *components = vec![
        signature_timestamp,
        json!({
            "anyValData": {
                "rVals": {
                    "ocspVals": [{"val": "MAEG"}]
                }
            }
        }),
        archive_timestamp,
    ];
    let expected_components = components.clone();
    let serialized = serde_json::to_string(&serialization).expect("flattened JWS JSON");

    let restored = JadesSignature::restore_archived(&serialized)
        .expect("restores B-LTA with anyValData evidence");
    let renewal_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let renewed = restored
        .renew_archive_timestamp(JadesValidationValues::default(), &renewal_authority)
        .expect("renews restored B-LTA");
    let renewed: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let renewed_components = renewed["header"]["etsiU"]
        .as_array()
        .expect("renewed etsiU");

    assert_eq!(&renewed_components[..3], expected_components);
    assert!(renewed_components[3]["arcTst"].is_object());
}

#[test]
fn restored_b_lta_accepts_attribute_validation_values() {
    let initial_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&initial_authority)
        .expect("the archive authority issues a token");
    let serialization: Value = serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let components = serialization["header"]["etsiU"]
        .as_array()
        .expect("etsiU components");
    let signature_timestamp = components
        .iter()
        .find(|component| component.get("sigTst").is_some())
        .expect("signature time-stamp component")
        .clone();
    let archive_timestamp = components
        .iter()
        .find(|component| component.get("arcTst").is_some())
        .expect("archive time-stamp component")
        .clone();

    for evidence in [
        json!({
            "axVals": [{"x509Cert": {"val": "MAEE"}}]
        }),
        json!({
            "arVals": {
                "ocspVals": [{"val": "MAEG"}]
            }
        }),
    ] {
        let mut serialization = serialization.clone();
        let components = serialization["header"]["etsiU"]
            .as_array_mut()
            .expect("etsiU components");
        *components = vec![
            signature_timestamp.clone(),
            evidence,
            archive_timestamp.clone(),
        ];
        let expected_components = components.clone();
        let serialized = serde_json::to_string(&serialization).expect("flattened JWS JSON");

        let restored = JadesSignature::restore_archived(&serialized)
            .expect("restores B-LTA with attribute validation values");
        let renewal_authority = TestAuthority {
            inputs: RefCell::new(Vec::new()),
        };
        let renewed = restored
            .renew_archive_timestamp(JadesValidationValues::default(), &renewal_authority)
            .expect("renews restored B-LTA");
        let renewed: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
        let renewed_components = renewed["header"]["etsiU"]
            .as_array()
            .expect("renewed etsiU");

        assert_eq!(&renewed_components[..3], expected_components);
        assert!(renewed_components[3]["arcTst"].is_object());
    }
}

#[test]
fn restored_b_lta_accepts_multiple_signature_timestamps() {
    let initial_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&initial_authority)
        .expect("the archive authority issues a token");
    let mut serialization: Value =
        serde_json::from_str(archived.as_str()).expect("flattened JWS JSON");
    let components = serialization["header"]["etsiU"]
        .as_array_mut()
        .expect("etsiU components");
    let signature_timestamp = components
        .iter()
        .find(|component| component.get("sigTst").is_some())
        .expect("signature time-stamp component")
        .clone();
    components.insert(1, signature_timestamp);
    let expected_components = components.clone();
    let serialized = serde_json::to_string(&serialization).expect("flattened JWS JSON");

    let restored = JadesSignature::restore_archived(&serialized)
        .expect("restores B-LTA with multiple signature time-stamps");
    let renewal_authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let renewed = restored
        .renew_archive_timestamp(JadesValidationValues::default(), &renewal_authority)
        .expect("renews restored B-LTA");
    let renewed: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let renewed_components = renewed["header"]["etsiU"]
        .as_array()
        .expect("renewed etsiU");

    assert_eq!(&renewed_components[..5], expected_components);
    assert!(renewed_components[5]["arcTst"].is_object());
}

#[test]
fn restoring_requires_a_complete_b_lta_signature() {
    let b_lt = b_lt_signature_with_encoding(b"payload", EtsiUEncoding::Base64Url);

    assert!(matches!(
        JadesSignature::restore_archived(b_lt.as_str()),
        Err(JadesRestoreError::NotArchived)
    ));
    assert!(matches!(
        JadesSignature::restore_archived("not-a-jws"),
        Err(JadesRestoreError::InvalidSerialization)
    ));

    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let base64_archived = b_lt_signature_with_encoding(b"payload", EtsiUEncoding::Base64Url)
        .add_archive_timestamp(&authority)
        .expect("archive timestamp");
    let mut invalid: Value =
        serde_json::from_str(base64_archived.as_str()).expect("flattened JWS JSON");
    invalid["header"]["etsiU"][0] = json!(
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(br#"{"sigTst":{"x":1,"x":2}}"#)
    );
    let invalid = serde_json::to_string(&invalid).expect("flattened JWS JSON");
    assert!(matches!(
        JadesSignature::restore_archived(&invalid),
        Err(JadesRestoreError::InvalidEtsiUEncoding { index: 0 })
    ));

    let clear_archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("archive timestamp");
    let restored = JadesSignature::restore_archived(clear_archived.as_str())
        .expect("restores clear JSON B-LTA");
    assert_eq!(restored.as_str(), clear_archived.as_str());
}

#[test]
fn archive_time_stamping_and_renewal_require_the_right_prior_level() {
    let authority = TestAuthority {
        inputs: RefCell::new(Vec::new()),
    };
    let b_t = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_timestamp(&[0x42; 64], &SignatureAuthority)
        .expect("the test TSA returns a signature time-stamp");
    assert!(matches!(
        b_t.add_archive_timestamp(&authority),
        Err(JadesArchiveTimestampError::RequiresLongTermEvidence)
    ));

    let b_lt = b_lt_signature(b"payload");
    assert!(matches!(
        b_lt.renew_archive_timestamp(JadesValidationValues::default(), &authority),
        Err(JadesArchiveTimestampError::RequiresArchiveTimestamp)
    ));

    let archived = b_lt_signature(b"payload")
        .add_archive_timestamp(&authority)
        .expect("archive timestamp");
    let renewed = archived
        .renew_archive_timestamp(JadesValidationValues::default(), &authority)
        .expect("renewal needs no new values when all needed evidence is already present");
    let jws: Value = serde_json::from_str(renewed.as_str()).expect("renewed JWS JSON");
    let components = jws["header"]["etsiU"].as_array().expect("renewed etsiU");
    assert_eq!(components.len(), 5);
    assert!(components[3]["arcTst"].is_object());
    assert!(components[4]["arcTst"].is_object());
    assert!(components[4].get("anyValData").is_none());
}
