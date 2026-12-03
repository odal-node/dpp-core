//! A `vc+cose` credential in a presentation: verified inside each kind of presentation, read
//! as a `data:` URL, and refused where Key Binding is required (VC-JOSE-COSE §3.3.1).
//!
//! Messages a signer would never write are forged with a genuine signature
//! ([`super::super::cose::common`]), so a refusal is the rule it names and not a signature that never
//! verified.

use serde_json::{Value, json};

use dpp_crypto::cose::CoseError;
use dpp_crypto::sd_jwt::KeyBindingPolicy;

use super::super::super::{
    JoseError, KeyBindingRequirement, VerifiedPresentation, VerifyOptions, sign_credential_cose,
    sign_presentation, sign_presentation_cose, sign_presentation_sd_jwt, verify_presentation,
    verify_presentation_cose, verify_presentation_sd_jwt,
};
use super::super::cose::common::{
    ALGORITHMS, AUDIENCE, claim, cwt, forged_credential, holder, issuer, tstr, uint,
};
use super::super::cose::common::{Header, array, bstr, forge_with_unprotected, map};
use crate::test_support::{
    KID, NOT_REQUIRED, cose_envelope, credential, presentation, public_key, signing_key,
};

// ── envelopes ─────────────────────────────────────────────────────────────────

fn signed_vc() -> Vec<u8> {
    sign_credential_cose(&credential(), &issuer(), KID, &[]).expect("signs")
}

fn present_jwt(members: Vec<Value>) -> Result<VerifiedPresentation, JoseError> {
    let token = sign_presentation(&presentation(members), &holder(), KID, &[]).expect("signs");
    verify_presentation(&token, &public_key("p384"), VerifyOptions::new())
}

fn present_sd(members: Vec<Value>) -> Result<VerifiedPresentation, JoseError> {
    let token = sign_presentation_sd_jwt(&presentation(members), &holder(), KID, &[], &[], None)
        .expect("signs")
        .serialise();
    verify_presentation_sd_jwt(
        &token,
        &public_key("p384"),
        VerifyOptions::new(),
        &NOT_REQUIRED,
    )
}

fn present_cose(members: Vec<Value>) -> Result<VerifiedPresentation, JoseError> {
    let message =
        sign_presentation_cose(&presentation(members), &holder(), KID, &[]).expect("signs");
    verify_presentation_cose(&message, &public_key("p384"), VerifyOptions::new())
}

type Present = fn(Vec<Value>) -> Result<VerifiedPresentation, JoseError>;
const OUTERS: [(&str, Present); 3] = [
    ("vp+jwt", present_jwt),
    ("vp+sd-jwt", present_sd),
    ("vp+cose", present_cose),
];

/// A `vc+cose` envelope verifies inside each kind of presentation, one at a time and all
/// together, under the issuer's key.
#[test]
fn a_vc_cose_envelope_verifies_inside_every_kind_of_presentation() {
    for (outer, present) in OUTERS {
        let verified =
            present(vec![cose_envelope(&signed_vc())]).unwrap_or_else(|e| panic!("{outer}: {e}"));

        let listed: Vec<_> = verified
            .envelopes()
            .iter()
            .map(|e| (e.index, e.media_type.as_str(), e.kid.as_deref()))
            .collect();
        assert_eq!(listed, [(0, "application/vc+cose", Some(KID))], "{outer}");
        assert_eq!(
            verified.envelopes()[0].verify(
                &public_key("p256"),
                VerifyOptions::new(),
                &NOT_REQUIRED
            ),
            Ok(credential()),
            "{outer}"
        );
        assert_eq!(
            verified.verify_credentials(VerifyOptions::new(), &NOT_REQUIRED, |_| Some(public_key(
                "p256"
            ))),
            Ok(vec![credential()]),
            "{outer}"
        );
        // Under the wrong key it is the credential that is refused, and the envelope is named.
        assert_eq!(
            verified.envelopes()[0].verify(
                &public_key("p384"),
                VerifyOptions::new(),
                &NOT_REQUIRED
            ),
            Err(JoseError::CredentialRefused {
                index: 0,
                source: Box::new(JoseError::Cose(CoseError::AlgorithmMismatch)),
            }),
            "{outer}"
        );
    }
}

/// What is inside an envelope is not read when the presentation is verified, whatever it is.
/// The credential is refused when it is verified, and the refusal says why.
#[test]
fn a_vc_cose_envelope_that_is_not_readable_is_refused_when_its_credential_is_verified() {
    let id = |data: &str| {
        json!({
            "@context": "https://www.w3.org/ns/credentials/v2",
            "type": "EnvelopedVerifiableCredential",
            "id": format!("data:application/vc+cose;base64,{data}"),
        })
    };
    let not_cose = base64_of(b"this is not a COSE_Sign1 message");
    for (outer, present) in OUTERS {
        for (data, reason) in [
            ("a-b_c", "unreadable"),
            ("A", "unreadable"),
            ("%%%", "unreadable"),
            (not_cose.as_str(), "not cose"),
            ("", "not cose"),
        ] {
            let verified =
                present(vec![id(data)]).unwrap_or_else(|e| panic!("{outer} {data}: {e}"));
            let refused = verified.envelopes()[0]
                .verify(&public_key("p256"), VerifyOptions::new(), &NOT_REQUIRED)
                .expect_err("refused");
            let JoseError::CredentialRefused { index: 0, source } = refused else {
                panic!("{outer} {data}: {refused:?}");
            };
            match reason {
                "unreadable" => assert!(
                    matches!(*source, JoseError::UnreadableEnvelopeData { .. }),
                    "{outer} {data}: {source:?}"
                ),
                _ => assert!(
                    matches!(*source, JoseError::Cose(_)),
                    "{outer} {data}: {source:?}"
                ),
            }
        }
    }
}

fn base64_of(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// The data is read as the WHATWG Infra Standard's forgiving-base64 decode reads it, so the same
/// message written padded, unpadded, wrapped in lines, or percent-encoded without `;base64`
/// verifies alike.
#[test]
fn a_vc_cose_envelope_may_be_written_in_any_encoding_a_data_url_reader_accepts() {
    let message = signed_vc();
    let padded = base64_of(&message);
    let unpadded = padded.trim_end_matches('=').to_owned();
    let wrapped: String = padded
        .as_bytes()
        .chunks(60)
        .map(|line| format!("{}\r\n", std::str::from_utf8(line).unwrap()))
        .collect();
    let percent: String = message.iter().map(|b| format!("%{b:02X}")).collect();
    let id = |media: &str, data: &str| {
        json!({
            "@context": "https://www.w3.org/ns/credentials/v2",
            "type": "EnvelopedVerifiableCredential",
            "id": format!("data:{media},{data}"),
        })
    };

    for member in [
        id("application/vc+cose;base64", &padded),
        id("application/vc+cose;base64", &unpadded),
        id("application/vc+cose;base64", &format!("{unpadded}\n")),
        id(
            "application/vc+cose;base64",
            &wrapped.replace("\r\n", "%0D%0A"),
        ),
        id("application/vc+cose", &percent),
        id("APPLICATION/VC+COSE;charset=binary;base64", &padded),
    ] {
        let verified = present_jwt(vec![member.clone()]).expect("verifies");
        assert_eq!(
            verified.envelopes()[0].verify(
                &public_key("p256"),
                VerifyOptions::new(),
                &NOT_REQUIRED
            ),
            Ok(credential()),
            "{member}"
        );
    }
}

/// A credential's `aud` is checked against the audience of the call that verifies it, as for the
/// other forms, and the time claims against its `now`.
#[test]
fn the_options_apply_to_the_credential_in_an_envelope() {
    let message = forged_credential(
        &credential(),
        &cwt(vec![
            claim(3, tstr("https://other.example")),
            claim(4, uint(100)),
        ]),
    );
    let verified = present_jwt(vec![cose_envelope(&message)]).expect("verifies");
    let envelope = &verified.envelopes()[0];
    let key = public_key("p256");
    let refused = |source: JoseError| JoseError::CredentialRefused {
        index: 0,
        source: Box::new(source),
    };

    assert_eq!(
        envelope.verify(&key, VerifyOptions::new(), &NOT_REQUIRED),
        Err(refused(JoseError::AudienceMismatch { audience: None }))
    );
    assert_eq!(
        envelope.verify(
            &key,
            VerifyOptions::new()
                .for_audience("https://other.example")
                .at(100),
            &NOT_REQUIRED
        ),
        Err(refused(JoseError::Expired))
    );
    assert!(
        envelope
            .verify(
                &key,
                VerifyOptions::new()
                    .for_audience("https://other.example")
                    .at(99),
                &NOT_REQUIRED
            )
            .is_ok()
    );
}

/// A `vc+cose` cannot carry a Key Binding JWT, so where Key Binding is required it is refused,
/// as a `vc+jwt` envelope is.
#[test]
fn a_vc_cose_envelope_is_refused_where_key_binding_is_required() {
    let required = KeyBindingRequirement::Required(KeyBindingPolicy {
        audience: AUDIENCE.to_owned(),
        nonce: "n".to_owned(),
        now: 1_000,
        max_age: 300,
        leeway: 60,
    });
    let verified = present_jwt(vec![cose_envelope(&signed_vc())]).expect("verifies");
    let expected = Err(JoseError::CredentialRefused {
        index: 0,
        source: Box::new(JoseError::KeyBindingMissing),
    });

    assert_eq!(
        verified.envelopes()[0]
            .verify(&public_key("p256"), VerifyOptions::new(), &required)
            .map(|_| ()),
        expected
    );
    assert_eq!(
        verified
            .verify_credentials(VerifyOptions::new(), &required, |_| Some(public_key(
                "p256"
            )))
            .map(|_| ()),
        expected
    );
}

/// The envelope is judged for what it is: its `type`, its `@context` and a `data:` URL `id`.
#[test]
fn an_envelope_that_is_not_an_envelope_is_refused_by_the_presentation() {
    for (member, reason) in [
        (
            json!("data:application/vc+cose;base64,AAAA"),
            "not a JSON object",
        ),
        (
            json!({"@context": "https://www.w3.org/ns/credentials/v2", "type": "Other", "id": "data:application/vc+cose;base64,AA"}),
            "type is not EnvelopedVerifiableCredential",
        ),
        (
            json!({"type": "EnvelopedVerifiableCredential", "id": "data:application/vc+cose;base64,AA"}),
            "@context is absent",
        ),
        (
            json!({"@context": "https://www.w3.org/ns/credentials/v2", "type": "EnvelopedVerifiableCredential", "id": "https://example.org/vc"}),
            "id is not a data: URL",
        ),
    ] {
        for (outer, present) in OUTERS {
            assert_eq!(
                present(vec![member.clone()]).map(|_| ()),
                Err(JoseError::MalformedEnvelope {
                    index: 0,
                    reason: reason.to_owned()
                }),
                "{outer}"
            );
        }
    }
}

#[test]
fn an_envelope_of_another_media_type_is_still_not_verified() {
    let verified = present_cose(vec![crate::test_support::foreign_envelope(
        "application/vc+ld+json",
    )])
    .expect("verifies");

    assert_eq!(
        verified.verify_credentials(VerifyOptions::new(), &NOT_REQUIRED, |_| Some(public_key(
            "p256"
        ))),
        Err(JoseError::UnsupportedEnvelopeFormat {
            index: 0,
            media_type: "application/vc+ld+json".to_owned()
        })
    );
}

/// Every algorithm's credential verifies in an envelope under its own key, and the key of
/// another algorithm is refused for its algorithm.
#[test]
fn an_envelope_verifies_under_each_algorithms_key_and_no_other() {
    for algorithm in ALGORITHMS {
        let signed =
            sign_credential_cose(&credential(), &signing_key(algorithm), KID, &[]).unwrap();
        let verified = present_cose(vec![cose_envelope(&signed)]).expect("verifies");
        for other in ALGORITHMS {
            let result = verified.envelopes()[0].verify(
                &public_key(other),
                VerifyOptions::new(),
                &NOT_REQUIRED,
            );
            assert_eq!(
                result.is_ok(),
                other == algorithm,
                "{algorithm} under {other}"
            );
        }
    }
}

// ── the kid, offered before verification ─────────────────────────────────────

const KID_A: &str = "https://issuer.example/keys#a";
const KID_B: &str = "https://issuer.example/keys#b";

/// A credential signed under `key` with `header`, as an envelope.
fn forged_envelope(key: &dpp_crypto::keystore::KeyEntry, header: &Header) -> Value {
    cose_envelope(&forge_with_unprotected(
        key,
        header,
        &map(&[]),
        &serde_json::to_vec(&credential()).expect("serialises"),
    ))
}

fn kid_of(member: Value) -> Option<String> {
    let verified = present_jwt(vec![member]).expect("the presentation verifies");
    verified.envelopes()[0].kid.clone()
}

/// A presentation of COSE envelopes from two keys is verified by the `kid` each names, with
/// one key looked up per envelope and none tried.
#[test]
fn envelopes_from_two_keys_verify_by_their_kid() {
    let from_a = sign_credential_cose(&credential(), &issuer(), KID_A, &[]).expect("signs");
    let from_b = sign_credential_cose(&credential(), &holder(), KID_B, &[]).expect("signs");
    let verified = present_jwt(vec![cose_envelope(&from_a), cose_envelope(&from_b)])
        .expect("the presentation verifies");

    let mut lookups = Vec::new();
    let credentials = verified
        .verify_credentials(VerifyOptions::new(), &NOT_REQUIRED, |envelope| {
            lookups.push(envelope.index);
            match envelope.kid.as_deref() {
                Some(KID_A) => Some(public_key("p256")),
                Some(KID_B) => Some(public_key("p384")),
                other => panic!("an unexpected kid: {other:?}"),
            }
        })
        .expect("each credential verifies under the key its kid names");
    assert_eq!(credentials, [credential(), credential()]);
    assert_eq!(lookups, [0, 1]);
}

/// The `kid` is a hint: an envelope whose `kid` names the wrong key fails at verification.
#[test]
fn an_envelope_whose_kid_names_the_wrong_key_is_refused() {
    let from_a = sign_credential_cose(&credential(), &issuer(), KID_A, &[]).expect("signs");
    let verified = present_jwt(vec![cose_envelope(&from_a)]).expect("verifies");
    assert_eq!(verified.envelopes()[0].kid.as_deref(), Some(KID_A));

    // A key of the same algorithm, so the refusal is the signature and not the algorithm.
    let wrong =
        crate::test_support::generated(dpp_crypto::jws::KeyAlgorithm::EcdsaP256).public_key();
    assert_eq!(
        verified.verify_credentials(VerifyOptions::new(), &NOT_REQUIRED, |_| Some(wrong.clone())),
        Err(JoseError::CredentialRefused {
            index: 0,
            source: Box::new(JoseError::Cose(CoseError::Signature)),
        })
    );
}

/// A message with no `kid` offers none.
#[test]
fn an_envelope_with_no_kid_offers_none() {
    let mut header = Header::credential(KID);
    header.kid = None;
    assert_eq!(kid_of(forged_envelope(&issuer(), &header)), None);
}

/// Only the protected header's `kid` is offered: one in the unprotected header is not,
/// because a verified message does not report it and nothing authenticates it.
#[test]
fn a_kid_in_the_unprotected_header_is_not_offered() {
    let mut header = Header::credential(KID);
    header.kid = None;
    let unprotected = map(&[(uint(4), bstr(b"https://issuer.example/keys#unprotected"))]);
    let message = forge_with_unprotected(&issuer(), &header, &unprotected, b"{}");
    assert_eq!(kid_of(cose_envelope(&message)), None);

    // With one in the protected header too, the label is in both and the message is refused.
    let message = forge_with_unprotected(&issuer(), &Header::credential(KID), &unprotected, b"{}");
    assert_eq!(kid_of(cose_envelope(&message)), None);
}

/// The key-free rules of the verifier apply to the hint: `crit` in either header and a
/// label twice in the unprotected header give none, as does a `kid` that is not UTF-8.
#[test]
fn a_message_its_verifier_would_refuse_offers_no_kid() {
    let crit = map(&[(uint(2), array(&[uint(1)]))]);
    // A map of two pairs, both with label 9.
    let repeated = [vec![0xa2], uint(9), uint(1), uint(9), uint(2)].concat();
    for unprotected in [crit, repeated] {
        let message =
            forge_with_unprotected(&issuer(), &Header::credential(KID), &unprotected, b"{}");
        assert_eq!(kid_of(cose_envelope(&message)), None);
    }

    let mut header = Header::credential(KID);
    header.kid = Some(bstr(&[0xff, 0xfe]));
    assert_eq!(kid_of(forged_envelope(&issuer(), &header)), None);
}

/// Data that is no `COSE_Sign1` offers no `kid`, and the presentation still verifies.
#[test]
fn unreadable_vc_cose_data_offers_no_kid() {
    for message in [&b"not cose"[..], &[][..], &[0xd2, 0x84][..]] {
        assert_eq!(kid_of(cose_envelope(message)), None);
    }
}
