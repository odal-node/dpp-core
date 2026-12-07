//! A recorded public key that is valid hex but names no point of its algorithm.
//!
//! [`PublicKeyInfo::public_key`] and [`PublicKeyInfo::thumbprint_uri`] refuse such a key where
//! they read it, so no identifier is derived from bytes that name no key. Each record is built
//! from JSON in the shape the store file holds, and read back by the store's own conversion.

use super::super::store::{KeyRecord, PublicKeyInfo};
use crate::jws::KeyAlgorithm;
use crate::keystore::SigningMaterial;

/// The RFC 8032 test 1 Ed25519 public key, which is a point of the curve.
const ED25519_TEST_1: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

/// [`ED25519_TEST_1`] with the first bit of its first byte flipped. The encoding is 32 bytes of
/// valid hex, but its y coordinate has no x on the curve, so it encodes no point.
const ED25519_NOT_A_POINT: &str =
    "d65a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

/// The record the store file holds for a key of `algorithm`, with `verifying_key_hex` as given,
/// read back as a [`PublicKeyInfo`] by the store's own conversion.
fn recorded(algorithm: KeyAlgorithm, verifying_key_hex: &str) -> PublicKeyInfo {
    let record: KeyRecord = serde_json::from_value(serde_json::json!({
        "encrypted_signing_key": [1],
        "nonce": [2],
        "fingerprint": "fp",
        "verifying_key_hex": verifying_key_hex,
        "algorithm": algorithm,
    }))
    .expect("a record of the store's shape");
    PublicKeyInfo::from(&record)
}

/// A valid EC key of `algorithm` as hex, and the same bytes with the low bit of the last byte
/// flipped. The last byte of a SEC1 uncompressed point is the low byte of y, so the flip takes
/// the point off its curve.
fn ec_point_and_off_curve(algorithm: KeyAlgorithm) -> (String, String) {
    let valid = SigningMaterial::generate(algorithm)
        .public_key()
        .as_bytes()
        .to_vec();
    let mut off_curve = valid.clone();
    *off_curve.last_mut().expect("a key has bytes") ^= 1;
    (hex::encode(valid), hex::encode(off_curve))
}

/// `public_key` and `thumbprint_uri` both refuse `not_a_point` under `algorithm`. The control is
/// `point`, the same record with a valid key, which both accept, so the refusal comes from the
/// bytes and not from the shape of the record.
fn assert_refused_as_not_a_point(algorithm: KeyAlgorithm, point: &str, not_a_point: &str) {
    let control = recorded(algorithm, point);
    assert!(
        control.public_key().is_ok(),
        "{algorithm:?}: the control key is a point"
    );
    assert!(
        control.thumbprint_uri().is_ok(),
        "{algorithm:?}: the control key has a thumbprint"
    );

    let refused = recorded(algorithm, not_a_point);
    assert!(
        refused.public_key().is_err(),
        "{algorithm:?}: public_key must refuse a recorded key that is not a point"
    );
    assert!(
        refused.thumbprint_uri().is_err(),
        "{algorithm:?}: thumbprint_uri must refuse a recorded key that is not a point"
    );
}

#[test]
fn a_recorded_ed25519_key_that_is_not_a_point_is_refused() {
    assert_refused_as_not_a_point(KeyAlgorithm::Ed25519, ED25519_TEST_1, ED25519_NOT_A_POINT);
}

#[test]
fn a_recorded_es256_key_that_is_not_a_point_is_refused() {
    let (point, not_a_point) = ec_point_and_off_curve(KeyAlgorithm::EcdsaP256);
    assert_refused_as_not_a_point(KeyAlgorithm::EcdsaP256, &point, &not_a_point);
}

#[test]
fn a_recorded_es384_key_that_is_not_a_point_is_refused() {
    let (point, not_a_point) = ec_point_and_off_curve(KeyAlgorithm::EcdsaP384);
    assert_refused_as_not_a_point(KeyAlgorithm::EcdsaP384, &point, &not_a_point);
}

#[test]
fn a_recorded_es512_key_that_is_not_a_point_is_refused() {
    let (point, not_a_point) = ec_point_and_off_curve(KeyAlgorithm::EcdsaP521);
    assert_refused_as_not_a_point(KeyAlgorithm::EcdsaP521, &point, &not_a_point);
}

/// A recorded key one byte short of its algorithm's encoding is refused by both readers too. It
/// is no key of that algorithm at all, not merely an off-curve one.
#[test]
fn a_recorded_key_of_the_wrong_length_is_refused() {
    for algorithm in [
        KeyAlgorithm::Ed25519,
        KeyAlgorithm::EcdsaP256,
        KeyAlgorithm::EcdsaP384,
        KeyAlgorithm::EcdsaP521,
    ] {
        let mut short = SigningMaterial::generate(algorithm)
            .public_key()
            .as_bytes()
            .to_vec();
        short.pop();
        let info = recorded(algorithm, &hex::encode(short));
        assert!(info.public_key().is_err(), "{algorithm:?}: public_key");
        assert!(
            info.thumbprint_uri().is_err(),
            "{algorithm:?}: thumbprint_uri"
        );
    }
}
