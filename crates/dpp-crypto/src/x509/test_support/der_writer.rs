//! DER written by hand, so that a test can write what no library would.

use der::asn1::ObjectIdentifier;
use der::{Decode, Encode};
use x509_cert::Certificate;

pub(crate) const SEQUENCE: u8 = 0x30;
pub(crate) const SET: u8 = 0x31;
pub(crate) const OCTETS: u8 = 0x04;
pub(crate) const INTEGER: u8 = 0x02;
pub(crate) const BITS: u8 = 0x03;

pub(crate) const SHA_256: &str = "2.16.840.1.101.3.4.2.1";
pub(crate) const ECDSA_SHA_256: &str = "1.2.840.10045.4.3.2";
/// The number RFC 5612 reserves for examples.
pub(crate) const EXAMPLE: &str = "1.3.6.1.4.1.32473.1";

pub(crate) fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let contents = parts.concat();
    let mut bytes = vec![tag];
    // The shortest form there is, as DER wants it.
    let length = u16::try_from(contents.len()).expect("less than 64 KiB");
    let [high, low] = length.to_be_bytes();
    match length {
        0..0x80 => bytes.push(low),
        0x80..0x100 => bytes.extend([0x81, low]),
        _ => bytes.extend([0x82, high, low]),
    }
    bytes.extend(contents);
    bytes
}

pub(crate) fn oid(text: &str) -> Vec<u8> {
    ObjectIdentifier::new_unwrap(text).to_der().expect("DER")
}

pub(crate) fn algorithm(text: &str) -> Vec<u8> {
    der(SEQUENCE, &[&oid(text)])
}

/// The issuer and the serial number of a certificate, each in DER.
pub(crate) fn issuer_and_serial_number(certificate: &[u8]) -> [Vec<u8>; 2] {
    let read = Certificate::from_der(certificate).expect("a certificate");
    let own = read.tbs_certificate();
    let issuer = own.issuer().to_der().expect("DER");
    [issuer, own.serial_number().to_der().expect("DER")]
}
