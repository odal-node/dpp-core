//! The algorithms of signatures, and what they state about themselves.

use der::Decode;
use p521::ecdsa::signature::hazmat::PrehashSigner;
use p521::ecdsa::{Signature, SigningKey};
use p521::elliptic_curve::Generate;
use x509_cert::spki::SubjectPublicKeyInfoOwned;

use super::super::X509Error;
use super::super::algorithm::{Hash, Scheme, verify};
use super::super::der_elements::only;
use super::super::test_support::{INTEGER, SEQUENCE, SHA_256, algorithm, der, oid};

const SHA_384: &str = "2.16.840.1.101.3.4.2.2";
const RSA_PSS: &str = "1.2.840.113549.1.1.10";
const MGF_1: &str = "1.2.840.113549.1.1.8";

fn scheme(parameters: &[u8]) -> Result<Scheme, X509Error> {
    let algorithm = der(SEQUENCE, &[&oid(RSA_PSS), parameters]);
    Scheme::read(&only(&algorithm, "an algorithm")?, None)
}

fn pss(members: &[&[u8]]) -> Result<Scheme, X509Error> {
    scheme(&der(SEQUENCE, members))
}

/// RFC 4055 §3.1.
#[test]
fn rsassa_pss_is_read_with_its_parameters() {
    let mask_with = |function: &str, hash: &str| {
        let mask = der(SEQUENCE, &[&oid(function), &algorithm(hash)]);
        der(0xa1, &[&mask])
    };
    let number = |tag, value: &[u8]| der(tag, &[&der(INTEGER, &[value])]);
    let hash = der(0xa0, &[&algorithm(SHA_256)]);
    let mask = mask_with(MGF_1, SHA_256);
    let salt = number(0xa2, &[32]);
    let expected = |salt| {
        let hash = Hash::Sha256;
        Ok(Scheme::RsaPss { hash, salt })
    };
    assert_eq!(pss(&[&hash, &mask, &salt]), expected(32));
    assert_eq!(pss(&[&hash, &mask]), expected(20));
    let trailer = |value| number(0xa3, &[value]);
    assert_eq!(pss(&[&hash, &mask, &salt, &trailer(1)]), expected(32));

    let not_supported = [
        pss(&[]),
        pss(&[&hash, &salt]),
        pss(&[&mask, &salt]),
        pss(&[&hash, &mask_with(MGF_1, SHA_384)]),
        pss(&[&hash, &mask_with(SHA_256, SHA_256)]),
        pss(&[&der(0xa0, &[&algorithm("1.3.14.3.2.26")]), &mask]),
    ];
    for refused in not_supported {
        assert!(
            matches!(refused, Err(X509Error::Unsupported(_))),
            "{refused:?}"
        );
    }
    let not_read = [
        scheme(&[]),
        scheme(&[5, 0]),
        pss(&[&mask, &hash]),
        pss(&[&hash, &hash, &mask]),
        pss(&[&hash, &mask, &trailer(2)]),
        pss(&[&hash, &mask, &number(0xa4, &[1])]),
        pss(&[&hash, &mask, &number(0xa2, &[0xff])]),
    ];
    for refused in not_read {
        assert!(
            matches!(refused, Err(X509Error::Malformed(_))),
            "{refused:?}"
        );
    }
}

/// The hash is up to the signer, and each of them is shorter than the numbers of this curve.
#[test]
fn p_521_goes_with_every_hash() {
    let signing_key = SigningKey::generate();
    let point = signing_key.verifying_key().to_sec1_point(false);
    let key = der(
        SEQUENCE,
        &[
            &der(SEQUENCE, &[&oid("1.2.840.10045.2.1"), &oid("1.3.132.0.35")]),
            &der(3, &[&[0], point.as_bytes()]),
        ],
    );
    let key = SubjectPublicKeyInfoOwned::from_der(&key).expect("a key");
    for (id, hash) in [
        ("1.2.840.10045.4.3.2", Hash::Sha256),
        ("1.2.840.10045.4.3.3", Hash::Sha384),
        ("1.2.840.10045.4.3.4", Hash::Sha512),
    ] {
        let signature: Signature = signing_key
            .sign_prehash(&hash.of(b"signed"))
            .expect("a signature");
        let signature = signature.to_der();
        let algorithm = algorithm(id);
        let algorithm = only(&algorithm, "an algorithm").expect("DER");
        let check = |bytes: &[u8]| verify(&key, &algorithm, None, bytes, signature.as_bytes());
        assert_eq!(check(b"signed"), Ok(()), "{hash:?}");
        assert_eq!(check(b"changed"), Err(X509Error::BrokenSignature));
    }
}

/// The numbers are of the form of a key, and no key belongs to them.
#[test]
fn an_rsa_key_is_measured_in_bits() {
    let check = |first: u8, octets: usize| {
        let mut modulus = vec![0xff; octets];
        modulus[0] = first;
        if first > 0x7f {
            modulus.insert(0, 0);
        }
        let exponent = der(INTEGER, &[&[1, 0, 1]]);
        let public = der(SEQUENCE, &[&der(INTEGER, &[&modulus]), &exponent]);
        let public = der(0x03, &[&[0], &public]);
        let kind = der(SEQUENCE, &[&oid("1.2.840.113549.1.1.1"), &[5, 0]]);
        let key = der(SEQUENCE, &[&kind, &public]);
        let key = SubjectPublicKeyInfoOwned::from_der(&key).expect("a key");
        let algorithm = der(SEQUENCE, &[&oid("1.2.840.113549.1.1.11"), &[5, 0]]);
        let algorithm = only(&algorithm, "an algorithm").expect("an algorithm");
        verify(&key, &algorithm, None, b"", &[1; 256])
    };
    assert_eq!(check(0xff, 256), Err(X509Error::BrokenSignature));
    for (first, octets) in [(0x7f, 256), (0x01, 256), (0xff, 96), (0xff, 1)] {
        assert_eq!(check(first, octets), Err(X509Error::WeakKey), "{octets}");
    }
    let too_long = check(0xff, 1025);
    assert!(
        matches!(too_long, Err(X509Error::Unsupported(_))),
        "{too_long:?}"
    );
}
