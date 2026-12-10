//! Transfer-record signing payload compatibility and binding tests.

use chrono::{Duration, Utc};
use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::KeyEntry;
use dpp_domain::{OperatorRole, PassportId, TransferEvidenceRef, TransferReason, TransferRecord};
use serde_json::json;
use uuid::Uuid;

fn legacy_transfer_verification_key() -> PublicKey {
    PublicKey::from_jwk(&json!({
        "crv": "Ed25519",
        "kty": "OKP",
        "x": "NvUhsjZe7Mdv8Esoc60o3ma1U5j2tFUTDsOQd39xMnI"
    }))
    .expect("legacy fixture public key")
}

#[test]
fn legacy_transfer_record_signature_still_verifies_byte_for_byte() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../fixtures/transfer/legacy_transfer_record.json"
    ))
    .expect("legacy transfer fixture JSON");
    let record: TransferRecord =
        serde_json::from_value(fixture.clone()).expect("legacy transfer fixture");
    assert_eq!(record.effective_at, None);
    assert_eq!(record.evidence_refs, None);
    assert_eq!(serde_json::to_value(&record).unwrap(), fixture);

    let key = legacy_transfer_verification_key();
    let expected_payload = dpp_crypto::jws::canonicalize(&record.signing_payload())
        .expect("canonicalize legacy signing payload");
    assert!(record.signing_payload().get("effectiveAt").is_none());
    assert!(record.signing_payload().get("evidenceRefs").is_none());

    for signature in [
        record.from_signature.as_deref(),
        record.node_acceptance_attestation.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        let verified_payload = dpp_crypto::jws::verifier::verify_jws_with_payload(signature, &key)
            .expect("legacy signature verifies");
        assert_eq!(verified_payload, expected_payload);
    }
}

fn signing_key() -> KeyEntry {
    KeyEntry::from_private_jwk(&json!({
        "alg": "EdDSA",
        "crv": "Ed25519",
        "d": "cbxP1TvbhLteRSspEvwxEuFKRDHWpGmPla8ePI0cmv8",
        "kty": "OKP",
        "x": "NvUhsjZe7Mdv8Esoc60o3ma1U5j2tFUTDsOQd39xMnI"
    }))
    .expect("transfer signing test key")
}

fn extended_record() -> TransferRecord {
    let from = dpp_tests::fixtures::make_operator(
        "did:web:transfer-from.example",
        "Transfer From",
        OperatorRole::Manufacturer,
        "DE",
    );
    let to = dpp_tests::fixtures::make_operator(
        "did:web:transfer-to.example",
        "Transfer To",
        OperatorRole::WasteManagementOperator,
        "DE",
    );
    TransferRecord {
        transfer_id: Uuid::now_v7(),
        passport_id: PassportId::new(),
        from_operator: from,
        to_operator: to,
        reason: TransferReason::WasteHandover,
        from_signature: None,
        node_acceptance_attestation: None,
        initiated_at: Utc::now(),
        effective_at: Some(Utc::now() - Duration::days(1)),
        evidence_refs: Some(vec![TransferEvidenceRef {
            document_type: "urn:example:waste-shipment".into(),
            sha256: "a".repeat(64),
        }]),
        completed_at: None,
        rejected_at: None,
        cancelled_at: None,
        notes: None,
    }
}

fn sign_payload(record: &TransferRecord, key: &KeyEntry) -> String {
    dpp_crypto::jws::signer::sign_typed_with(
        key,
        &record.signing_payload(),
        "transfer-signing-test",
        None,
        None,
    )
    .expect("sign transfer payload")
}

#[test]
fn extended_transfer_record_signs_and_verifies() {
    let record = extended_record();
    let key = signing_key();
    let signature = sign_payload(&record, &key);
    let verified_payload =
        dpp_crypto::jws::verifier::verify_jws_with_payload(&signature, &key.public_key())
            .expect("extended transfer signature verifies");

    assert_eq!(
        verified_payload,
        dpp_crypto::jws::canonicalize(&record.signing_payload())
            .expect("canonicalize extended transfer payload")
    );
    assert_eq!(
        record.signing_payload()["effectiveAt"],
        json!(record.effective_at)
    );
    assert_eq!(
        record.signing_payload()["evidenceRefs"][0]["documentType"],
        "urn:example:waste-shipment"
    );
    assert_eq!(
        record.signing_payload()["evidenceRefs"][0]["sha256"],
        "a".repeat(64)
    );
}

fn assert_tampering_breaks_signature(original: &TransferRecord, tampered: &TransferRecord) {
    let key = signing_key();
    let original_signature = sign_payload(original, &key);
    let tampered_signature = sign_payload(tampered, &key);
    let original_parts: Vec<_> = original_signature.split('.').collect();
    let tampered_parts: Vec<_> = tampered_signature.split('.').collect();
    let forged = format!(
        "{}.{}.{}",
        original_parts[0], tampered_parts[1], original_parts[2]
    );

    assert!(matches!(
        dpp_crypto::jws::verifier::verify_jws(&forged, &key.public_key()),
        Err(dpp_crypto::jws::JwsError::SignatureDoesNotVerify)
    ));
}

#[test]
fn changing_effective_at_breaks_the_signature() {
    let original = extended_record();
    let mut tampered = original.clone();
    tampered.effective_at = Some(tampered.effective_at.unwrap() + Duration::days(1));

    assert_tampering_breaks_signature(&original, &tampered);
}

#[test]
fn changing_evidence_type_breaks_the_signature() {
    let original = extended_record();
    let mut tampered = original.clone();
    tampered.evidence_refs.as_mut().unwrap()[0].document_type = "urn:example:acceptance".into();

    assert_tampering_breaks_signature(&original, &tampered);
}

#[test]
fn changing_evidence_digest_breaks_the_signature() {
    let original = extended_record();
    let mut tampered = original.clone();
    tampered.evidence_refs.as_mut().unwrap()[0].sha256 = "b".repeat(64);

    assert_tampering_breaks_signature(&original, &tampered);
}
