//! What restoration checks of the validation data in `etsiU`, and of the header that names
//! the signing certificate.
//!
//! A component such as `{"xVals": null}` carries a name that counts as evidence and nothing
//! that is, and a stage chosen from names alone would let an archive time-stamp seal it.
//! The shapes are Annex B's (clauses 5.3.5.2 to 5.3.5.6); where a `tstVD` goes is clause
//! 5.3.6.1.

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::common::{FAKE_DER, FAKE_TOKEN, header};
use super::lifecycle::{b_t, clear_b_lta, evidence, restore_error, rewrite_components};
use super::restore_refusals::restored_with;

fn certificates() -> Value {
    json!([{"x509Cert": {"val": "MAEB"}}])
}

fn revocation() -> Value {
    json!({"crlVals": [{"val": "MAEC"}], "ocspVals": [{"val": "MAEG"}]})
}

fn signature_time_stamp_only() -> String {
    b_t(EtsiUEncoding::ClearJson).into_string()
}

#[test]
fn restoration_refuses_validation_data_that_is_not_the_shape_annex_b_gives_it() {
    let bad_certificates = [
        json!(null),
        json!([]),
        json!({}),
        json!("MAEB"),
        json!([{}]),
        json!([{"x509Cert": {"val": "MAEB"}, "otherCert": {"val": "MAEB"}}]),
        json!([{"x509Cert": "MAEB"}]),
        json!([{"x509Cert": {"val": "***"}}]),
        json!([{"x509Cert": {"val": ""}}]),
        json!([{"x509Cert": {"val": "MAEB", "extra": 1}}]),
        json!([{"crl": {"val": "MAEB"}}]),
    ];
    let bad_revocation = [
        json!(null),
        json!([]),
        json!({}),
        json!({"crlVals": []}),
        json!({"crlVals": [{"val": "***"}]}),
        json!({"crlVals": {"val": "MAEC"}}),
        json!({"unknown": [{"val": "MAEC"}]}),
        json!({"otherVals": ["not an object"]}),
    ];
    let bad_values = [
        json!(null),
        json!([]),
        json!({}),
        json!({"xVals": null}),
        json!({"xVals": []}),
        json!({"rVals": {}}),
        json!({"unknown": 1}),
        json!({"xVals": certificates(), "unknown": 1}),
    ];
    let cases = [
        ("xVals", &bad_certificates[..]),
        ("axVals", &bad_certificates[..]),
        ("rVals", &bad_revocation[..]),
        ("arVals", &bad_revocation[..]),
        ("anyValData", &bad_values[..]),
        ("tstVD", &bad_values[..]),
    ];

    for (name, values) in cases {
        for value in values {
            // At index 1, straight after the `sigTst`, which is also where a `tstVD`
            // belongs, so a refusal is about the value and not the place.
            let serialized = rewrite_components(&signature_time_stamp_only(), |components| {
                components.insert(1, json!({ name: value }));
            });
            assert!(
                matches!(
                    restore_error(&serialized),
                    JadesRestoreError::InvalidEvidenceComponent { index: 1, name: found }
                        if found == name
                ),
                "{name}: {value} must be refused"
            );
        }
    }
}

#[test]
fn restoration_accepts_every_shape_annex_b_allows() {
    let serialized = rewrite_components(&signature_time_stamp_only(), |components| {
        components.extend([
            json!({"tstVD": {"xVals": certificates(), "rVals": revocation()}}),
            json!({"xVals": [
                {"x509Cert": {"val": "MAEB"}},
                {"otherCert": {"val": "MAEC", "encoding": "urn:example:cert", "specRef": "x"}},
            ]}),
            json!({"rVals": {
                "crlVals": [{"val": "MAEC"}],
                "ocspVals": [{"val": "MAEG"}],
                "otherVals": [{"any": "object"}],
            }}),
            json!({"axVals": certificates()}),
            json!({"arVals": revocation()}),
            json!({"anyValData": {"xVals": certificates()}}),
        ]);
    });

    JadesSignature::restore(&serialized).expect("each of these is what Annex B describes");
}

#[test]
fn a_tst_vd_must_immediately_follow_the_time_stamp_it_holds_validation_data_for() {
    let tst_vd = json!({"tstVD": {"xVals": certificates()}});
    let unrelated = json!({"xVals": certificates()});
    let arrange = |layout: &[&str]| {
        rewrite_components(&signature_time_stamp_only(), |all| {
            let sig_tst = all[0].clone();
            *all = layout
                .iter()
                .map(|part| match *part {
                    "sigTst" => sig_tst.clone(),
                    "tstVD" => tst_vd.clone(),
                    _ => unrelated.clone(),
                })
                .collect();
        })
    };

    for (case, layout, misplaced_at) in [
        ("before the sigTst", vec!["tstVD", "sigTst"], 0),
        (
            "after another kind of component",
            vec!["sigTst", "xVals", "tstVD"],
            2,
        ),
        ("a second one in a row", vec!["sigTst", "tstVD", "tstVD"], 2),
    ] {
        assert!(
            matches!(
                restore_error(&arrange(&layout)),
                JadesRestoreError::MisplacedTimestampValidationData { index }
                    if index == misplaced_at
            ),
            "{case} must be refused"
        );
    }

    // Straight after a `sigTst`, and straight after an `arcTst`: where the builder puts them.
    JadesSignature::restore(&arrange(&["sigTst", "tstVD", "xVals"]))
        .expect("a tstVD after a sigTst");
    let after_archive_time_stamp =
        rewrite_components(&clear_b_lta(), |all| all.push(tst_vd.clone()));
    JadesSignature::restore_archived(&after_archive_time_stamp).expect("a tstVD after an arcTst");
}

#[test]
fn a_signing_time_at_a_zero_utc_offset_is_accepted_in_either_spelling() {
    // Clause 5.2.1 asks for the UTC time in RFC 3339, and its example ends in `Z`; RFC 3339
    // writes the same time `+00:00`. An offset that is not zero is a different spelling of
    // a different clock, and is refused with the fraction (see `restore_refusals`).
    for sig_t in ["2019-11-19T17:28:15Z", "2019-11-19T17:28:15+00:00"] {
        restored_with(|header| {
            header.as_object_mut().expect("object").remove("iat");
            header["sigT"] = json!(sig_t);
        })
        .unwrap_or_else(|error| panic!("{sig_t} is a UTC time: {error}"));
    }
}

struct NeverAsked;

impl TimestampAuthority for NeverAsked {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        unreachable!("a header that cannot be baseline is refused before the port is asked");
    }
}

struct Issues;

impl TimestampAuthority for Issues {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(FAKE_TOKEN.to_vec())
    }
}

#[test]
fn a_header_that_names_the_certificate_only_through_x5c_is_not_time_stamped() {
    let chain = vec![base64::engine::general_purpose::STANDARD.encode(FAKE_DER)];
    let only_x5c = prepare(
        &JadesHeader {
            certificate: CertificateRef::Chain(chain),
            ..header()
        },
        b"payload",
    )
    .expect("a header with x5c alone can still be prepared, for a B-B or lower-level use");

    assert!(matches!(
        only_x5c.assemble_with_timestamp(&[0x42; 64], &NeverAsked),
        Err(JadesTimestampError::NoCertificateDigest)
    ));

    // The two forms that carry a digest are time-stamped as before.
    let with_digest = [
        CertificateRef::thumbprint_of_der(FAKE_DER),
        CertificateRef::chain_of_der(&[FAKE_DER.to_vec()]).expect("a chain with its digest"),
    ];
    for certificate in with_digest {
        prepare(
            &JadesHeader {
                certificate,
                ..header()
            },
            b"payload",
        )
        .expect("prepares")
        .assemble_with_timestamp(&[0x42; 64], &Issues)
        .expect("a digest of the signing certificate is what Table 1 asks for");
    }
}

/// Clause 5.3.6.1: a time-stamp's validation data goes straight after the time-stamp, which
/// need not be the first unsigned component of a signature made elsewhere.
#[test]
fn evidence_is_put_after_the_time_stamp_wherever_that_stands() {
    let elsewhere = rewrite_components(&signature_time_stamp_only(), |components| {
        components.insert(0, json!({"cSig": "a counter signature"}));
    });
    let long_term = JadesSignature::restore(&elsewhere)
        .expect("restores")
        .add_long_term_evidence(evidence())
        .expect("takes evidence");

    let written: Value = serde_json::from_str(long_term.as_str()).expect("flattened JWS JSON");
    let names: Vec<&str> = written["header"]["etsiU"]
        .as_array()
        .expect("components")
        .iter()
        .flat_map(|component| component.as_object().expect("an object").keys())
        .map(String::as_str)
        .collect();
    assert_eq!(names, ["cSig", "sigTst", "tstVD", "xVals", "rVals"]);
}
