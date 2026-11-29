//! B-LTA archive restoration and renewal.

use std::cell::RefCell;

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::archive_timestamp::{TestAuthority, b_lt_signature, b_lt_signature_with_encoding};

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
