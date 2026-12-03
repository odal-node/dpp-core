//! A signature taken from B-T to B-LTA over days, across restarts.
//!
//! Restoration is how a stage survives a process: the stage lives in the components, and
//! `restore` reads it back from them. The property that matters is that a restored
//! signature continues byte for byte as the original would have, so most of what follows
//! compares the two. What restoration refuses is in `restore_refusals`.

use std::cell::RefCell;

use base64::Engine;
use serde_json::{Value, json};

use super::super::*;
use super::archive_timestamp::{TestAuthority, b_lt_signature_with_encoding};
use super::common::{B64, FAKE_TOKEN, header};

struct TokenAuthority;

impl TimestampAuthority for TokenAuthority {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(FAKE_TOKEN.to_vec())
    }
}

/// A port that answers with whatever bytes it was given, for the refusals.
struct FixedToken(Vec<u8>);

impl TimestampAuthority for FixedToken {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(self.0.clone())
    }
}

impl ArchiveTimestampAuthority for FixedToken {
    type Error = std::io::Error;

    fn timestamp_archive(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(self.0.clone())
    }
}

/// A port that is down.
struct Unavailable;

impl TimestampAuthority for Unavailable {
    type Error = std::io::Error;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Err(std::io::Error::other("service unavailable"))
    }
}

impl ArchiveTimestampAuthority for Unavailable {
    type Error = std::io::Error;

    fn timestamp_archive(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Err(std::io::Error::other("service unavailable"))
    }
}

pub(super) fn archive_authority() -> TestAuthority {
    TestAuthority {
        inputs: RefCell::new(Vec::new()),
    }
}

pub(super) fn b_t(encoding: EtsiUEncoding) -> JadesSignature {
    prepare(&header(), b"payload")
        .expect("prepares")
        .assemble_with_timestamp_with_encoding(&[0x42; 64], &TokenAuthority, encoding)
        .expect("the test TSA returns a token")
}

pub(super) fn evidence() -> JadesLongTermEvidence {
    JadesLongTermEvidence {
        signature: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x01]],
            crls: vec![vec![0x30, 0x01, 0x02]],
            ..JadesValidationValues::default()
        },
        signature_timestamp: JadesValidationValues {
            certificates: vec![vec![0x30, 0x01, 0x04]],
            ..JadesValidationValues::default()
        },
    }
}

pub(super) fn clear_b_lta() -> String {
    b_lt_signature_with_encoding(b"payload", EtsiUEncoding::ClearJson)
        .add_archive_timestamp(&archive_authority())
        .expect("archive timestamp")
        .into_string()
}

pub(super) fn base64url_b_lta() -> String {
    b_lt_signature_with_encoding(b"payload", EtsiUEncoding::Base64Url)
        .add_archive_timestamp(&archive_authority())
        .expect("archive timestamp")
        .into_string()
}

/// `jws` with `change` applied to its flattened JSON.
pub(super) fn rewrite(jws: &str, change: impl FnOnce(&mut Value)) -> String {
    let mut value: Value = serde_json::from_str(jws).expect("flattened JWS JSON");
    change(&mut value);
    serde_json::to_string(&value).expect("JSON")
}

/// `jws` with `change` applied to its clear-JSON `etsiU` components.
pub(super) fn rewrite_components(jws: &str, change: impl FnOnce(&mut Vec<Value>)) -> String {
    rewrite(jws, |value| {
        change(
            value["header"]["etsiU"]
                .as_array_mut()
                .expect("etsiU components"),
        );
    })
}

/// `jws` with its protected header replaced by `header`. The signature is no longer over
/// it, which restoration does not check.
pub(super) fn with_protected_header(jws: &str, header: &Value) -> String {
    rewrite(jws, |value| {
        value["protected"] = json!(B64.encode(serde_json::to_vec(header).expect("header JSON")));
    })
}

pub(super) fn restore_error(jws: &str) -> JadesRestoreError {
    JadesSignature::restore(jws).expect_err("restoration refuses this serialization")
}

#[test]
fn a_signature_restored_at_each_stage_continues_exactly_as_the_original_would() {
    for encoding in [EtsiUEncoding::ClearJson, EtsiUEncoding::Base64Url] {
        let original_b_t = b_t(encoding);
        let restored_b_t = JadesSignature::restore(original_b_t.as_str()).expect("restores B-T");
        assert_eq!(restored_b_t.as_str(), original_b_t.as_str());

        let original_b_lt = original_b_t
            .add_long_term_evidence(evidence())
            .expect("B-LT");
        let resumed_b_lt = restored_b_t
            .add_long_term_evidence(evidence())
            .expect("a restored B-T accepts B-LT evidence");
        assert_eq!(
            resumed_b_lt.as_str(),
            original_b_lt.as_str(),
            "{encoding:?}"
        );

        let restored_b_lt = JadesSignature::restore(original_b_lt.as_str()).expect("restores B-LT");
        let (original_authority, resumed_authority) = (archive_authority(), archive_authority());
        let original_b_lta = original_b_lt
            .add_archive_timestamp(&original_authority)
            .expect("B-LTA");
        let resumed_b_lta = restored_b_lt
            .add_archive_timestamp(&resumed_authority)
            .expect("a restored B-LT accepts an archive time-stamp");
        assert_eq!(
            resumed_b_lta.as_str(),
            original_b_lta.as_str(),
            "{encoding:?}"
        );
        assert_eq!(
            resumed_authority.inputs.borrow()[0],
            original_authority.inputs.borrow()[0],
            "the archive time-stamp covers the same bytes"
        );

        let restored_b_lta =
            JadesSignature::restore_archived(original_b_lta.as_str()).expect("restores B-LTA");
        let (original_authority, resumed_authority) = (archive_authority(), archive_authority());
        let original_renewal = original_b_lta
            .renew_archive_timestamp(JadesValidationValues::default(), &original_authority)
            .expect("renewal");
        let resumed_renewal = restored_b_lta
            .renew_archive_timestamp(JadesValidationValues::default(), &resumed_authority)
            .expect("a restored B-LTA renews");
        assert_eq!(
            resumed_renewal.as_str(),
            original_renewal.as_str(),
            "{encoding:?}"
        );
        assert_eq!(
            resumed_authority.inputs.borrow()[0],
            original_authority.inputs.borrow()[0]
        );
    }
}

#[test]
fn a_restored_signature_accepts_only_the_stage_that_follows_the_one_it_is_at() {
    let authority = archive_authority();
    let at_b_t = JadesSignature::restore(b_t(EtsiUEncoding::Base64Url).as_str()).expect("B-T");
    assert!(matches!(
        at_b_t.add_archive_timestamp(&authority),
        Err(JadesArchiveTimestampError::RequiresLongTermEvidence)
    ));
    assert!(matches!(
        at_b_t.renew_archive_timestamp(JadesValidationValues::default(), &authority),
        Err(JadesArchiveTimestampError::RequiresArchiveTimestamp)
    ));

    let b_lt = b_t(EtsiUEncoding::Base64Url)
        .add_long_term_evidence(evidence())
        .expect("B-LT");
    let at_b_lt = JadesSignature::restore(b_lt.as_str()).expect("B-LT");
    assert!(matches!(
        at_b_lt.add_long_term_evidence(evidence()),
        Err(JadesValidationError::RequiresSignatureTimestamp)
    ));

    let at_b_lta = JadesSignature::restore_archived(&base64url_b_lta()).expect("B-LTA");
    assert!(matches!(
        at_b_lta.add_long_term_evidence(evidence()),
        Err(JadesValidationError::RequiresSignatureTimestamp)
    ));
    assert!(
        matches!(
            at_b_lta.add_archive_timestamp(&authority),
            Err(JadesArchiveTimestampError::ArchiveAlreadyPresent)
        ),
        "a signature that already has an archive time-stamp is told to renew it"
    );

    // `restore_archived` is the strict form: it answers for B-LTA only.
    assert!(matches!(
        JadesSignature::restore_archived(b_t(EtsiUEncoding::Base64Url).as_str()),
        Err(JadesRestoreError::NotArchived)
    ));
    assert!(matches!(
        JadesSignature::restore_archived(b_lt.as_str()),
        Err(JadesRestoreError::NotArchived)
    ));
}

#[test]
fn a_restored_signature_with_several_signature_time_stamps_cannot_take_evidence_for_one() {
    let serialized = rewrite_components(b_t(EtsiUEncoding::ClearJson).as_str(), |components| {
        let again = components[0].clone();
        components.push(again);
    });

    let restored = JadesSignature::restore(&serialized).expect("several sigTst are allowed");
    assert!(matches!(
        restored.add_long_term_evidence(evidence()),
        Err(JadesValidationError::MultipleSignatureTimestamps)
    ));
}

#[test]
fn a_failed_authority_costs_the_caller_nothing() {
    let prepared = prepare(&header(), b"payload").expect("prepares");
    let signature = [0x42; 64];
    assert!(matches!(
        prepared.assemble_with_timestamp(&signature, &Unavailable),
        Err(JadesTimestampError::Authority(_))
    ));
    let b_t = prepared
        .assemble_with_timestamp(&signature, &TokenAuthority)
        .expect("the same prepared signature is timestamped once the service is back");

    let b_lt = b_t.add_long_term_evidence(evidence()).expect("B-LT");
    assert!(matches!(
        b_lt.add_archive_timestamp(&Unavailable),
        Err(JadesArchiveTimestampError::Authority(_))
    ));
    let authority = archive_authority();
    let b_lta = b_lt
        .add_archive_timestamp(&authority)
        .expect("the B-LT signature is still there to be time-stamped");

    assert!(matches!(
        b_lta.renew_archive_timestamp(JadesValidationValues::default(), &Unavailable),
        Err(JadesArchiveTimestampError::Authority(_))
    ));
    b_lta
        .renew_archive_timestamp(JadesValidationValues::default(), &authority)
        .expect("the B-LTA signature is still there to be renewed");
}

#[test]
fn bytes_that_are_not_a_time_stamp_token_are_refused_before_they_are_written() {
    let prepared = prepare(&header(), b"payload").expect("prepares");

    // A TimeStampResp is a DER SEQUENCE too, but it opens with its PKIStatusInfo.
    let response = vec![0x30, 0x05, 0x30, 0x03, 0x02, 0x01, 0x00];
    let base64_text = B64.encode(FAKE_TOKEN).into_bytes();
    let truncated = FAKE_TOKEN[..FAKE_TOKEN.len() - 1].to_vec();
    let mut trailing = FAKE_TOKEN.to_vec();
    trailing.push(0);
    let b_lt = b_t(EtsiUEncoding::Base64Url)
        .add_long_term_evidence(evidence())
        .expect("B-LT");
    for bytes in [response, base64_text, truncated, trailing] {
        assert!(
            matches!(
                prepared.assemble_with_timestamp(&[0x42; 64], &FixedToken(bytes.clone())),
                Err(JadesTimestampError::NotATimeStampToken)
            ),
            "accepted as a signature time-stamp: {bytes:02x?}"
        );
        assert!(
            matches!(
                b_lt.add_archive_timestamp(&FixedToken(bytes.clone())),
                Err(JadesArchiveTimestampError::NotATimeStampToken)
            ),
            "accepted as an archive time-stamp: {bytes:02x?}"
        );
    }
}

#[test]
fn an_empty_signature_has_nothing_to_time_stamp() {
    assert!(matches!(
        prepare(&header(), b"payload")
            .expect("prepares")
            .assemble_with_timestamp(&[], &TokenAuthority),
        Err(JadesTimestampError::EmptySignature)
    ));
}
