#![no_main]
//! Fuzz restoration of serialized B-T, B-LT, and B-LTA signatures.
//! Valid inputs are assembled with the same fixed signature and timestamp-token
//! fixtures used by the JAdES tests; arbitrary bytes exercise untrusted storage.
//! Property: restoration never panics, successful results restore idempotently,
//! and whatever the archived entry point accepts also restores the ordinary way.
//! The fixtures pin that the archived entry point refuses B-T and B-LT and accepts
//! B-LTA; fuzzed input cannot be checked for an archive time-stamp independently.

use std::convert::Infallible;
use std::sync::LazyLock;

use dpp_crypto::jades::{
    ArchiveTimestampAuthority, CertificateRef, JadesHeader, JadesLongTermEvidence,
    JadesRestoreError, JadesSignature, JadesValidationValues, TimestampAuthority, prepare,
};
use libfuzzer_sys::fuzz_target;

const FAKE_TOKEN: [u8; 17] = [
    0x30, 0x0f, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02, 0xa0, 0x02, 0x30,
    0x00,
];
const FAKE_DER: &[u8] = b"\x30\x82\x01\x0a-not-a-real-certificate-";

struct Authority;

impl TimestampAuthority for Authority {
    type Error = Infallible;

    fn timestamp(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(FAKE_TOKEN.to_vec())
    }
}

impl ArchiveTimestampAuthority for Authority {
    type Error = Infallible;

    fn timestamp_archive(&self, _: &[u8]) -> Result<Vec<u8>, Self::Error> {
        Ok(FAKE_TOKEN.to_vec())
    }
}

static SIGNATURES: LazyLock<Vec<String>> = LazyLock::new(|| {
    let header = JadesHeader {
        alg: "EdDSA".to_owned(),
        iat: 1_770_000_000,
        certificate: CertificateRef::thumbprint_of_der(FAKE_DER),
        content_type: None,
    };
    let prepared = prepare(&header, b"fuzzed restore fixture").expect("valid JAdES header");
    let b_t = prepared
        .assemble_with_timestamp(&[0x42; 64], &Authority)
        .expect("fixed signature timestamp token");
    let b_lt = b_t
        .clone()
        .add_long_term_evidence(JadesLongTermEvidence {
            signature: JadesValidationValues {
                certificates: vec![vec![0x30, 0x01, 0x01]],
                ..JadesValidationValues::default()
            },
            signature_timestamp: JadesValidationValues {
                certificates: vec![vec![0x30, 0x01, 0x04]],
                ..JadesValidationValues::default()
            },
        })
        .expect("fixed long-term validation evidence");
    let b_lta = b_lt
        .add_archive_timestamp(&Authority)
        .expect("fixed archive timestamp token");

    let signatures = [b_t, b_lt, b_lta]
        .into_iter()
        .map(|signature| signature.as_str().to_owned())
        .collect::<Vec<_>>();
    for signature in &signatures {
        assert!(
            JadesSignature::restore(signature).is_ok(),
            "valid fixture restores"
        );
    }
    for signature in &signatures[..2] {
        assert!(
            matches!(
                JadesSignature::restore_archived(signature),
                Err(JadesRestoreError::NotArchived)
            ),
            "a signature with no archive time-stamp is refused as archived"
        );
    }
    assert!(
        JadesSignature::restore_archived(&signatures[2]).is_ok(),
        "a B-LTA signature restores as archived"
    );
    signatures
});

fn check_restore(input: &str) {
    if let Ok(signature) = JadesSignature::restore(input) {
        let restored =
            JadesSignature::restore(signature.as_str()).expect("restored signature restores again");
        assert_eq!(restored.as_str(), signature.as_str());
    }
    if let Ok(archived) = JadesSignature::restore_archived(input) {
        let restored = JadesSignature::restore(input)
            .expect("an archived signature also passes ordinary restoration");
        assert_eq!(restored.as_str(), archived.as_str());
        let restored_archived = JadesSignature::restore_archived(archived.as_str())
            .expect("an archived signature restores again");
        assert_eq!(restored_archived.as_str(), archived.as_str());
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(input) = std::str::from_utf8(data) {
        check_restore(input);
    }

    if let Some((&selector, edits)) = data.split_first() {
        let seed = &SIGNATURES[usize::from(selector) % SIGNATURES.len()];
        let mut mutated = seed.as_bytes().to_vec();
        for pair in edits.chunks(2) {
            if mutated.is_empty() {
                break;
            }
            let position = usize::from(pair[0]) % mutated.len();
            let mask = pair.get(1).copied().unwrap_or_default();
            mutated[position] ^= mask;
        }
        if let Ok(input) = std::str::from_utf8(&mutated) {
            check_restore(input);
        }
    }
});
