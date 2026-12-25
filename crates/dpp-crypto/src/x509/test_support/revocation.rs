//! Revocation lists and OCSP responses that can be wrong in every way.

use chrono::{DateTime, Utc};
use der::Decode;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use x509_cert::Certificate;

use super::authority::{Authority, june};
use super::der_writer::{
    BITS, ECDSA_SHA_256, INTEGER, OCTETS, SEQUENCE, SHA_256, algorithm, der,
    issuer_and_serial_number, oid,
};

const SHA_1: &str = "1.3.14.3.2.26";
const ENUMERATED: u8 = 0x0a;
/// Two values of `CertStatus`.
pub(crate) const GOOD: [u8; 2] = [0x80, 0];
pub(crate) const UNKNOWN: [u8; 2] = [0x82, 0];
const YES: [u8; 3] = [0x01, 0x01, 0xff];

fn utc_time(time: DateTime<Utc>) -> Vec<u8> {
    let text = time.format("%y%m%d%H%M%SZ").to_string();
    der(0x17, &[text.as_bytes()])
}

fn general_time(time: DateTime<Utc>) -> Vec<u8> {
    let text = time.format("%Y%m%d%H%M%SZ").to_string();
    der(0x18, &[text.as_bytes()])
}

pub(crate) fn extension(id: &str, value: &[u8]) -> Vec<u8> {
    der(SEQUENCE, &[&oid(id), &der(OCTETS, &[value])])
}

pub(crate) fn critical(id: &str, value: &[u8]) -> Vec<u8> {
    der(SEQUENCE, &[&oid(id), &YES, &der(OCTETS, &[value])])
}

fn signed(signer: &Authority, contents: &[u8], after: &[u8]) -> Vec<u8> {
    let signature = [vec![0], signer.sign(contents)].concat();
    let signature = der(BITS, &[&signature]);
    der(
        SEQUENCE,
        &[contents, &algorithm(ECDSA_SHA_256), &signature, after],
    )
}

/// An entry of a list: `certificate` was revoked at `time`.
pub(crate) fn revoked(certificate: &Authority, time: DateTime<Utc>, reason: Option<u8>) -> Vec<u8> {
    let [_, serial_number] = issuer_and_serial_number(&certificate.certificate);
    let reason = reason.map(|reason| {
        let reason = extension("2.5.29.21", &der(ENUMERATED, &[&[reason]]));
        der(SEQUENCE, &[&reason])
    });
    let reason = reason.unwrap_or_default();
    der(SEQUENCE, &[&serial_number, &utc_time(time), &reason])
}

/// A revocation list. [`ListDraft::of`] is good and empty.
pub(crate) struct ListDraft<'a> {
    signer: &'a Authority,
    /// Left out for version 1.
    pub(crate) version: Option<u8>,
    pub(crate) entries: Vec<Vec<u8>>,
    pub(crate) extensions: Vec<Vec<u8>>,
    pub(crate) this_update: DateTime<Utc>,
    pub(crate) next_update: Option<DateTime<Utc>>,
}

impl<'a> ListDraft<'a> {
    pub(crate) fn of(signer: &'a Authority) -> Self {
        Self {
            signer,
            version: Some(1),
            entries: Vec::new(),
            extensions: Vec::new(),
            this_update: june(14),
            next_update: Some(june(21)),
        }
    }

    pub(crate) fn naming(signer: &'a Authority, entry: Vec<u8>) -> Self {
        let mut draft = Self::of(signer);
        draft.entries.push(entry);
        draft
    }

    pub(crate) fn write(&self) -> Vec<u8> {
        let signer = Certificate::from_der(&self.signer.certificate).expect("a certificate");
        let subject = der::Encode::to_der(signer.tbs_certificate().subject()).expect("DER");
        let some = |tag: u8, parts: &[Vec<u8>]| {
            let list = der(SEQUENCE, &[&parts.concat()]);
            match (parts.is_empty(), tag) {
                (true, _) => Vec::new(),
                (false, SEQUENCE) => list,
                (false, tag) => der(tag, &[&list]),
            }
        };
        let version = self.version.map(|version| der(INTEGER, &[&[version]]));
        let contents = der(
            SEQUENCE,
            &[
                &version.unwrap_or_default(),
                &algorithm(ECDSA_SHA_256),
                &subject,
                &utc_time(self.this_update),
                &self.next_update.map(utc_time).unwrap_or_default(),
                &some(SEQUENCE, &self.entries),
                &some(0xa0, &self.extensions),
            ],
        );
        signed(self.signer, &contents, &[])
    }
}

fn key_of(authority: &Authority) -> Vec<u8> {
    let read = Certificate::from_der(&authority.certificate).expect("a certificate");
    let key = read.tbs_certificate().subject_public_key_info();
    key.subject_public_key.raw_bytes().to_vec()
}

/// An OCSP response. [`ResponseDraft::of`] says that a certificate is good.
pub(crate) struct ResponseDraft<'a> {
    certificate: &'a Authority,
    issuer: &'a Authority,
    pub(crate) signer: &'a Authority,
    /// The certificates that come with it.
    pub(crate) certificates: Vec<Vec<u8>>,
    /// A whole `CertStatus` each, for as many answers about the certificate.
    pub(crate) statuses: Vec<Vec<u8>>,
    pub(crate) is_sha_1: bool,
    pub(crate) this_update: DateTime<Utc>,
    pub(crate) next_update: Option<DateTime<Utc>>,
    /// Of each answer.
    pub(crate) extensions: Vec<Vec<u8>>,
}

impl<'a> ResponseDraft<'a> {
    pub(crate) fn of(certificate: &'a Authority, issuer: &'a Authority) -> Self {
        Self {
            certificate,
            issuer,
            signer: issuer,
            certificates: Vec::new(),
            statuses: vec![GOOD.to_vec()],
            is_sha_1: true,
            this_update: june(14),
            next_update: Some(june(21)),
            extensions: Vec::new(),
        }
    }

    pub(crate) fn revoke(&mut self, time: DateTime<Utc>, reason: Option<u8>) {
        let reason = reason.map(|reason| der(0xa0, &[&der(ENUMERATED, &[&[reason]])]));
        let reason = reason.unwrap_or_default();
        self.statuses = vec![der(0xa1, &[&general_time(time), &reason])];
    }

    pub(crate) fn write(&self) -> Vec<u8> {
        let [name, serial_number] = issuer_and_serial_number(&self.certificate.certificate);
        let hash = |bytes: &[u8]| {
            if self.is_sha_1 {
                der(OCTETS, &[&Sha1::digest(bytes)])
            } else {
                der(OCTETS, &[&Sha256::digest(bytes)])
            }
        };
        let hash_algorithm = algorithm(if self.is_sha_1 { SHA_1 } else { SHA_256 });
        let id = der(
            SEQUENCE,
            &[
                &hash_algorithm,
                &hash(&name),
                &hash(&key_of(self.issuer)),
                &serial_number,
            ],
        );
        let next_update = self
            .next_update
            .map(|time| der(0xa0, &[&general_time(time)]));
        let extensions = match &self.extensions[..] {
            [] => Vec::new(),
            some => der(0xa1, &[&der(SEQUENCE, &[&some.concat()])]),
        };
        let next_update = next_update.unwrap_or_default();
        let answer = |status: &Vec<u8>| {
            let this_update = general_time(self.this_update);
            let parts: [&[u8]; 5] = [&id, status, &this_update, &next_update, &extensions];
            der(SEQUENCE, &parts)
        };
        let answers: Vec<_> = self.statuses.iter().map(answer).collect();
        let data = der(
            SEQUENCE,
            &[
                &der(0xa2, &[&der(OCTETS, &[&Sha1::digest(key_of(self.signer))])]),
                &general_time(self.this_update),
                &der(SEQUENCE, &[&answers.concat()]),
            ],
        );
        let certificates = match &self.certificates[..] {
            [] => Vec::new(),
            some => der(0xa0, &[&der(SEQUENCE, &[&some.concat()])]),
        };
        let response = signed(self.signer, &data, &certificates);
        let basic = [&oid("1.3.6.1.5.5.7.48.1.1")[..], &der(OCTETS, &[&response])];
        let success = der(ENUMERATED, &[&[0]]);
        der(SEQUENCE, &[&success, &der(0xa0, &[&der(SEQUENCE, &basic)])])
    }
}
