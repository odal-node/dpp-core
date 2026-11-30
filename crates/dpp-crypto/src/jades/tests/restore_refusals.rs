//! What restoration refuses: a serialization the next stage cannot be built on.
//!
//! Each case starts from a genuine signature and changes one thing, so a refusal names the
//! rule that was broken and nothing else. The rules are ETSI TS 119 182-1 Table 1 and
//! clauses 5.3.1, 5.3.6.2.3 and 5.4.3.3; restoration checks structure, never signatures or
//! tokens.

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::common::{B64, FAKE_TOKEN, header};
use super::lifecycle::{
    b_t, base64url_b_lta, clear_b_lta, restore_error, rewrite, rewrite_components,
    with_protected_header,
};

#[test]
fn restoration_refuses_a_protected_header_the_archive_input_does_not_cover() {
    let archived = clear_b_lta();
    let protected: Value = serde_json::from_slice(
        &B64.decode(
            serde_json::from_str::<Value>(&archived).expect("JSON")["protected"]
                .as_str()
                .expect("protected segment"),
        )
        .expect("base64url"),
    )
    .expect("protected header JSON");

    for (parameter, value) in [
        (
            "sigD",
            json!({"mId": "http://uri.etsi.org/19182/ObjectIdByURI", "pars": []}),
        ),
        ("crit", json!(["sigD"])),
        ("b64", json!(false)),
        ("b64", json!("true")),
    ] {
        let mut header = protected.clone();
        header[parameter] = value;
        assert!(
            matches!(
                restore_error(&with_protected_header(&archived, &header)),
                JadesRestoreError::UnsupportedProtectedParameter { name } if name == parameter
            ),
            "{parameter} must be refused"
        );
    }

    let mut explicit = protected;
    explicit["b64"] = json!(true);
    JadesSignature::restore(&with_protected_header(&archived, &explicit))
        .expect("`b64: true` is the default spelled out, and the input is the same");
}

#[test]
fn restoration_refuses_references_where_table_1_wants_validation_material() {
    for name in ["xRefs", "axRefs", "rRefs", "arRefs", "sigRTst", "rfsTst"] {
        for serialized in [clear_b_lta(), b_t(EtsiUEncoding::ClearJson).into_string()] {
            let with_reference = rewrite_components(&serialized, |components| {
                components.insert(1, json!({ name: [] }));
            });
            assert!(
                matches!(
                    restore_error(&with_reference),
                    JadesRestoreError::ForbiddenComponent { index: 1, name: found } if found == name
                ),
                "{name} must be refused"
            );
        }
    }
}

#[test]
fn restoration_refuses_a_second_certificate_or_revocation_container() {
    for (name, value) in [
        ("xVals", json!([{"x509Cert": {"val": "MAEB"}}])),
        ("rVals", json!({"crlVals": [{"val": "MAEC"}]})),
        ("axVals", json!([{"x509Cert": {"val": "MAEB"}}])),
        ("arVals", json!({"crlVals": [{"val": "MAEC"}]})),
    ] {
        // Two of each, ahead of the archive time-stamp.
        let serialized = rewrite_components(&clear_b_lta(), |components| {
            components.insert(1, json!({ name: value.clone() }));
            components.insert(1, json!({ name: value }));
        });
        assert!(
            matches!(
                restore_error(&serialized),
                JadesRestoreError::DuplicateComponent { name: found } if found == name
            ),
            "a second {name} must be refused"
        );
    }
}

#[test]
fn restoration_refuses_a_time_stamp_container_that_is_not_rfc_3161() {
    let token = B64.encode(FAKE_TOKEN);
    let standard_token = base64::engine::general_purpose::STANDARD.encode(FAKE_TOKEN);
    assert_ne!(
        token, standard_token,
        "padding tells the two alphabets apart"
    );
    let good = json!({"val": standard_token});

    for (case, container) in [
        (
            "a token that is a bare string",
            json!({"tstTokens": ["AQ=="]}),
        ),
        ("no tokens", json!({"tstTokens": []})),
        ("no tokens member", json!({})),
        ("a container that is not an object", json!([good.clone()])),
        (
            "two tokens in a sigTst",
            json!({"tstTokens": [good.clone(), good.clone()]}),
        ),
        (
            "a token of another type",
            json!({"tstTokens": [{"val": standard_token, "type": "urn:example:token"}]}),
        ),
        (
            "a value that is not a TimeStampToken",
            json!({"tstTokens": [{"val": "AQ=="}]}),
        ),
        (
            "a value that is not base64",
            json!({"tstTokens": [{"val": "***"}]}),
        ),
        (
            "a value that is not a string",
            json!({"tstTokens": [{"val": 1}]}),
        ),
        (
            "a member the schema does not have",
            json!({"tstTokens": [good.clone()], "extra": 1}),
        ),
    ] {
        let serialized = rewrite_components(&clear_b_lta(), |components| {
            components[0] = json!({ "sigTst": container });
        });
        assert!(
            matches!(
                restore_error(&serialized),
                JadesRestoreError::InvalidTimestampContainer {
                    index: 0,
                    name: "sigTst"
                }
            ),
            "{case}"
        );
    }
}

#[test]
fn restoration_refuses_a_canonicalization_that_contradicts_the_encoding() {
    // Clear JSON: every container but sigTst names its algorithm, and sigTst never does.
    let serialized = rewrite_components(&clear_b_lta(), |components| {
        components[0]["sigTst"]["canonAlg"] = json!("https://www.rfc-editor.org/rfc/rfc8785");
    });
    assert!(matches!(
        restore_error(&serialized),
        JadesRestoreError::InconsistentCanonicalization {
            index: 0,
            name: "sigTst"
        }
    ));

    let last = clear_b_lta();
    let serialized = rewrite_components(&last, |components| {
        let archive = components.last_mut().expect("arcTst");
        archive["arcTst"]
            .as_object_mut()
            .expect("container")
            .remove("canonAlg");
    });
    assert!(matches!(
        restore_error(&serialized),
        JadesRestoreError::InconsistentCanonicalization { name: "arcTst", .. }
    ));

    // Base64url: no container names one.
    let serialized = rewrite(&base64url_b_lta(), |value| {
        let components = value["header"]["etsiU"].as_array_mut().expect("etsiU");
        let last = components.last_mut().expect("arcTst");
        let mut component: Value = serde_json::from_slice(
            &B64.decode(last.as_str().expect("encoded"))
                .expect("base64url"),
        )
        .expect("component JSON");
        component["arcTst"]["canonAlg"] = json!("https://www.rfc-editor.org/rfc/rfc8785");
        *last = json!(B64.encode(serde_json::to_vec(&component).expect("JSON")));
    });
    assert!(matches!(
        restore_error(&serialized),
        JadesRestoreError::InconsistentCanonicalization { name: "arcTst", .. }
    ));
}

#[test]
fn restoration_needs_a_signature_time_stamp_and_evidence_before_an_archive_time_stamp() {
    let without_signature_time_stamp = rewrite_components(&clear_b_lta(), |components| {
        components.remove(0);
    });
    assert!(matches!(
        restore_error(&without_signature_time_stamp),
        JadesRestoreError::MissingSignatureTimestamp
    ));

    // An archive time-stamp straight over a B-T signature is not B-LTA.
    let without_evidence = rewrite_components(&clear_b_lta(), |components| {
        components.retain(|component| {
            component.get("sigTst").is_some() || component.get("arcTst").is_some()
        });
    });
    assert!(matches!(
        restore_error(&without_evidence),
        JadesRestoreError::NotArchived
    ));
}

#[test]
fn restoration_refuses_what_is_not_a_signature_it_could_have_built_on() {
    let archived = clear_b_lta();

    assert!(matches!(
        restore_error("not a signature"),
        JadesRestoreError::InvalidSerialization
    ));
    assert!(matches!(
        restore_error(&rewrite(&archived, |value| {
            value["payload"] = json!("not*canonical");
        })),
        JadesRestoreError::InvalidSegmentEncoding
    ));
    assert!(matches!(
        restore_error(&rewrite(&archived, |value| {
            value["signature"] = json!("");
        })),
        JadesRestoreError::InvalidSegmentEncoding
    ));
    assert!(matches!(
        restore_error(&rewrite(&archived, |value| {
            value["header"]["x"] = json!(1);
        })),
        JadesRestoreError::UnsupportedUnprotectedParameter
    ));
    assert!(matches!(
        restore_error(&rewrite(&archived, |value| {
            value.as_object_mut().expect("object").remove("header");
        })),
        JadesRestoreError::MissingEtsiU
    ));
    assert!(matches!(
        restore_error(&rewrite(&archived, |value| {
            value["header"]["etsiU"] = json!([]);
        })),
        JadesRestoreError::InvalidEtsiU
    ));

    // A compact JWS is a B-B signature, and has no components to restore.
    let compact = prepare(&header(), b"payload")
        .expect("prepares")
        .assemble(&[0x42; 64]);
    assert!(matches!(
        restore_error(compact.as_str()),
        JadesRestoreError::InvalidSerialization
    ));
}
