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
        // Two of each, ahead of the archive time-stamp and after the `tstVD` that has to
        // follow the `sigTst`.
        let serialized = rewrite_components(&clear_b_lta(), |components| {
            components.insert(2, json!({ name: value.clone() }));
            components.insert(2, json!({ name: value }));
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
    // Its `tstVD` goes with it: one left at the start would be misplaced, and this is about
    // the signature time-stamp that is missing.
    let without_signature_time_stamp = rewrite_components(&clear_b_lta(), |components| {
        components.retain(|component| {
            component.get("sigTst").is_none() && component.get("tstVD").is_none()
        });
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
        .assemble(&[0x42; 64])
        .expect("assembles");
    assert!(matches!(
        restore_error(compact.as_str()),
        JadesRestoreError::InvalidSerialization
    ));
}

/// The protected header of `jws`, as the signature was built with it.
fn protected_header(jws: &str) -> Value {
    let value: Value = serde_json::from_str(jws).expect("flattened JWS JSON");
    serde_json::from_slice(
        &B64.decode(value["protected"].as_str().expect("protected segment"))
            .expect("base64url"),
    )
    .expect("protected header JSON")
}

/// A signature of this crate's own, its protected header changed by `change`.
pub(super) fn restored_with(
    change: impl FnOnce(&mut Value),
) -> Result<JadesSignature, JadesRestoreError> {
    let archived = clear_b_lta();
    let mut header = protected_header(&archived);
    change(&mut header);
    JadesSignature::restore(&with_protected_header(&archived, &header))
}

#[test]
fn restoration_needs_an_algorithm_that_names_a_digital_signature() {
    for (case, alg) in [
        ("none", Some(json!("none"))),
        ("HS256", Some(json!("HS256"))),
        ("HS384", Some(json!("HS384"))),
        ("HS512", Some(json!("HS512"))),
        ("a key-encryption algorithm", Some(json!("RSA-OAEP"))),
        ("a key-wrapping algorithm", Some(json!("A128KW"))),
        ("a key-agreement algorithm", Some(json!("ECDH-ES"))),
        ("blank", Some(json!("  "))),
        ("a number", Some(json!(256))),
        ("absent", None),
    ] {
        let result = restored_with(|header| match &alg {
            Some(alg) => header["alg"] = alg.clone(),
            None => {
                header.as_object_mut().expect("object").remove("alg");
            }
        });
        assert!(
            matches!(result, Err(JadesRestoreError::InvalidAlgorithm)),
            "{case} must be refused"
        );
    }

    for alg in [
        "EdDSA", "ES256", "ES384", "ES512", "RS256", "PS384", "Ed25519", "Ed448",
    ] {
        restored_with(|header| header["alg"] = json!(alg))
            .unwrap_or_else(|error| panic!("{alg} names a digital signature: {error}"));
    }
}

#[test]
fn restoration_needs_one_reference_to_the_signing_certificate() {
    let without = |header: &mut Value| {
        let object = header.as_object_mut().expect("object");
        for name in ["x5t#S256", "x5c", "sigX5ts", "x5t#o"] {
            object.remove(name);
        }
    };
    assert!(matches!(
        restored_with(without),
        Err(JadesRestoreError::MissingCertificateReference)
    ));

    // Any one of the three digest references is enough, and the rest are not required.
    for (name, value) in [
        ("x5t#S256", json!("A".repeat(43))),
        (
            "sigX5ts",
            json!([{"digAlg": "x", "digVal": "AA"}, {"digAlg": "x", "digVal": "AA"}]),
        ),
        ("x5t#o", json!({"digAlg": "sha-512", "digVal": "AA"})),
    ] {
        restored_with(|header| {
            without(header);
            header[name] = value;
        })
        .unwrap_or_else(|error| panic!("{name} references the certificate: {error}"));
    }

    // `x5c` carries the certificate and references nothing: clause 5.1.7 accepts it, and
    // Table 1's certificate-reference service does not.
    let result = restored_with(|header| {
        without(header);
        header["x5c"] = json!(["MAEB"]);
    });
    assert!(matches!(
        result,
        Err(JadesRestoreError::MissingCertificateReference)
    ));
}

#[test]
fn restoration_needs_a_claimed_signing_time_in_the_form_the_standard_gives() {
    let without_iat = |header: &mut Value| {
        header.as_object_mut().expect("object").remove("iat");
    };
    assert!(matches!(
        restored_with(without_iat),
        Err(JadesRestoreError::MissingSigningTime)
    ));

    for (case, change) in [
        ("a fractional iat", ("iat", json!(1_770_000_000.5))),
        ("an iat spelled 1.0", ("iat", json!(1.0))),
        ("a string iat", ("iat", json!("1770000000"))),
        (
            "a fractional sigT",
            ("sigT", json!("2019-11-19T17:28:15.500Z")),
        ),
        (
            "a sigT with an offset",
            ("sigT", json!("2019-11-19T18:28:15+01:00")),
        ),
        ("a sigT that is not a time", ("sigT", json!("yesterday"))),
        ("a numeric sigT", ("sigT", json!(1_770_000_000))),
    ] {
        let result = restored_with(|header| {
            if change.0 == "sigT" {
                without_iat(header);
            }
            header[change.0] = change.1.clone();
        });
        assert!(
            matches!(result, Err(JadesRestoreError::InvalidSigningTime)),
            "{case} must be refused"
        );
    }

    // The legacy `sigT` of a signature made before iat was required is a signing time.
    restored_with(|header| {
        without_iat(header);
        header["sigT"] = json!("2019-11-19T17:28:15Z");
    })
    .expect("a whole-second UTC sigT is a claimed signing time");
}

#[test]
fn restoration_refuses_the_header_parameters_the_standard_or_the_next_stage_rules_out() {
    // `x5t` is what clause 5.1.6 says a JAdES signature shall not contain; `adoTst` puts
    // validation data where `JadesLongTermEvidence` cannot.
    for name in ["x5t", "adoTst"] {
        let result = restored_with(|header| header[name] = json!({"tstTokens": []}));
        assert!(
            matches!(
                result,
                Err(JadesRestoreError::UnsupportedProtectedParameter { name: found }) if found == name
            ),
            "{name} must be refused"
        );
    }
}

#[test]
fn a_certificate_reference_that_is_present_must_also_hold_something() {
    let only = |header: &mut Value, name: &str, value: Value| {
        let object = header.as_object_mut().expect("object");
        for other in ["x5t#S256", "x5c", "sigX5ts", "x5t#o"] {
            object.remove(other);
        }
        // An `x5c` is not a reference by itself, so one under test sits beside a digest.
        if name == "x5c" {
            object.insert(
                "x5t#o".to_owned(),
                json!({"digAlg": "sha-512", "digVal": "AA"}),
            );
        }
        object.insert(name.to_owned(), value);
    };
    let digest = json!({"digAlg": "sha-512", "digVal": "AA"});
    for (case, name, value) in [
        ("an empty x5c", "x5c", json!([])),
        ("an x5c that is not an array", "x5c", json!("MAEB")),
        ("an x5c entry that is not base64", "x5c", json!(["***"])),
        ("an x5c entry that is empty", "x5c", json!([""])),
        ("an empty x5t#S256", "x5t#S256", json!("")),
        ("an x5t#S256 of the wrong length", "x5t#S256", json!("AAAA")),
        ("an x5t#S256 that is not a string", "x5t#S256", json!(7)),
        (
            "an x5t#o with no digest",
            "x5t#o",
            json!({"digAlg": "sha-512"}),
        ),
        (
            "an x5t#o with an extra member",
            "x5t#o",
            json!({"digAlg": "a", "digVal": "AA", "x": 1}),
        ),
        (
            "a single sigX5ts reference",
            "sigX5ts",
            json!([digest.clone()]),
        ),
        ("a sigX5ts that is not an array", "sigX5ts", digest.clone()),
    ] {
        let result = restored_with(|header| only(header, name, value));
        assert!(
            matches!(result, Err(JadesRestoreError::InvalidCertificateReference)),
            "{case} must be refused"
        );
    }

    // The two halves of the form this crate builds must name the same certificate.
    let result = restored_with(|header| {
        header["x5c"] = json!(["MAEB"]);
        header["x5t#S256"] = json!("A".repeat(43));
    });
    assert!(matches!(
        result,
        Err(JadesRestoreError::InvalidCertificateReference)
    ));
}
