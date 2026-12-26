//! A time-stamping service that can make every mistake.

use rcgen::{
    CertificateParams, CustomExtension, DnType, KeyPair, KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
    SigningKey, date_time_ymd,
};
use sha1::Sha1;
use sha2::{Digest, Sha256};

use crate::x509::test_support::{
    ECDSA_SHA_256, EXAMPLE, INTEGER, OCTETS, SEQUENCE, SET, SHA_256, algorithm, der,
    issuer_and_serial_number, oid,
};

pub(super) const TIME_STAMPING: &str = "1.3.6.1.5.5.7.3.8";
pub(super) const CODE_SIGNING: &str = "1.3.6.1.5.5.7.3.3";
pub(super) const CONTENT_TYPE: &str = "1.2.840.113549.1.9.3";
pub(super) const MESSAGE_DIGEST: &str = "1.2.840.113549.1.9.4";
/// A hash, or something else in its place.
pub(super) type HashOf = fn(&[u8]) -> Vec<u8>;

/// `id-aa-signingCertificateV2`, and the older attribute with SHA-1.
pub(super) const NAMED: (&str, HashOf) = ("1.2.840.113549.1.9.16.2.47", |certificate| {
    Sha256::digest(certificate).to_vec()
});
pub(super) const NAMED_OLDER: (&str, HashOf) = ("1.2.840.113549.1.9.16.2.12", |certificate| {
    Sha1::digest(certificate).to_vec()
});

/// What a token holds. [`Draft::good`] is accepted, and every test changes one thing.
pub(super) struct Draft {
    /// The extended key usages of the certificate, and whether the extension is critical.
    pub(super) usages: Vec<&'static str>,
    pub(super) is_critical: bool,
    /// What the certificate says its key is for. Nothing if it is empty.
    pub(super) key_usages: Vec<KeyUsagePurpose>,
    /// From when until when the key may sign, if the certificate says so.
    pub(super) key_period: Option<[&'static str; 2]>,
    pub(super) version: u8,
    pub(super) hash_algorithm: &'static str,
    pub(super) time: &'static str,
    /// Whatever follows the time in the `TSTInfo`.
    pub(super) after_time: Vec<u8>,
    /// The attributes that name the certificate, each with its hash of it.
    pub(super) names: Vec<(&'static str, HashOf)>,
    /// The hash the signer names, and how it hashes the content.
    pub(super) digest: (&'static str, HashOf),
    pub(super) is_digest_twice: bool,
    /// The one of the two attributes about the content that is left out, if one is.
    pub(super) left_out: Option<&'static str>,
    /// Whether the signed attributes are in the order of DER.
    pub(super) is_in_order: bool,
    pub(super) has_certificate: bool,
    /// Whatever stands before the certificate of the service in the token, made from it.
    pub(super) before_certificate: fn(&[u8]) -> Vec<u8>,
    pub(super) signers: usize,
    /// Changes the `TSTInfo` after it was signed.
    pub(super) after_signing: fn(&mut Vec<u8>),
}

impl Draft {
    pub(super) fn good() -> Self {
        Self {
            usages: vec![TIME_STAMPING],
            is_critical: true,
            key_usages: Vec::new(),
            key_period: None,
            version: 1,
            hash_algorithm: SHA_256,
            time: "20280314100000Z",
            after_time: Vec::new(),
            names: vec![NAMED],
            digest: (SHA_256, |content| Sha256::digest(content).to_vec()),
            is_digest_twice: false,
            left_out: None,
            is_in_order: true,
            has_certificate: true,
            before_certificate: |_| Vec::new(),
            signers: 1,
            after_signing: |_| {},
        }
    }

    /// A token of a service that vouches for itself.
    pub(super) fn token(&self, stamped: &[u8]) -> Vec<u8> {
        let key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).expect("a key");
        self.token_of(&self.certificate(&key), &key, stamped)
    }

    pub(super) fn token_of(&self, certificate: &[u8], key: &KeyPair, stamped: &[u8]) -> Vec<u8> {
        let mut info = der(
            SEQUENCE,
            &[
                &der(INTEGER, &[&[self.version]]),
                &oid(EXAMPLE),
                &der(
                    SEQUENCE,
                    &[
                        &algorithm(self.hash_algorithm),
                        &der(OCTETS, &[&Sha256::digest(stamped)]),
                    ],
                ),
                &der(INTEGER, &[&[7]]),
                &der(0x18, &[self.time.as_bytes()]),
                &self.after_time,
            ],
        );
        let (digest_algorithm, hash_content) = self.digest;
        let attribute = |id, value: &[u8]| der(SEQUENCE, &[&oid(id), &der(SET, &[value])]);
        let digest = attribute(MESSAGE_DIGEST, &der(OCTETS, &[&hash_content(&info)]));
        let kind = attribute(CONTENT_TYPE, &oid("1.2.840.113549.1.9.16.1.4"));
        let mut attributes = match self.left_out {
            Some(CONTENT_TYPE) => vec![digest.clone()],
            Some(MESSAGE_DIGEST) => vec![kind],
            _ => vec![kind, digest.clone()],
        };
        if self.is_digest_twice {
            attributes.push(digest);
        }
        for (id, hash) in &self.names {
            let named = der(SEQUENCE, &[&der(OCTETS, &[&hash(certificate)])]);
            let named = der(SEQUENCE, &[&der(SEQUENCE, &[&named])]);
            attributes.push(attribute(id, &named));
        }
        attributes.sort();
        if !self.is_in_order {
            attributes.reverse();
        }
        let attributes = attributes.concat();
        let signature = key.sign(&der(SET, &[&attributes])).expect("a signature");
        (self.after_signing)(&mut info);

        let [issuer, serial_number] = issuer_and_serial_number(certificate);
        let signer = der(
            SEQUENCE,
            &[
                &der(INTEGER, &[&[1]]),
                &der(SEQUENCE, &[&issuer, &serial_number]),
                &algorithm(digest_algorithm),
                &der(0xa0, &[&attributes]),
                &algorithm(ECDSA_SHA_256),
                &der(OCTETS, &[&signature]),
            ],
        );
        let certificates = if self.has_certificate {
            der(
                0xa0,
                &[&(self.before_certificate)(certificate), certificate],
            )
        } else {
            Vec::new()
        };
        let signed = der(
            SEQUENCE,
            &[
                &der(INTEGER, &[&[3]]),
                &der(SET, &[&algorithm(SHA_256)]),
                &der(
                    SEQUENCE,
                    &[
                        &oid("1.2.840.113549.1.9.16.1.4"),
                        &der(0xa0, &[&der(OCTETS, &[&info])]),
                    ],
                ),
                &certificates,
                &der(SET, &[&signer.repeat(self.signers)]),
            ],
        );
        der(
            SEQUENCE,
            &[&oid("1.2.840.113549.1.7.2"), &der(0xa0, &[&signed])],
        )
    }

    /// A certificate that is valid in 2028.
    fn certificate(&self, key: &KeyPair) -> Vec<u8> {
        let mut params = CertificateParams::default();
        params
            .distinguished_name
            .push(DnType::CommonName, "A test service");
        params.not_before = date_time_ymd(2028, 1, 1);
        params.not_after = date_time_ymd(2028, 12, 31);
        params.key_usages.clone_from(&self.key_usages);
        if !self.usages.is_empty() {
            let usages: Vec<_> = self.usages.iter().map(|usage| oid(usage)).collect();
            let usages: Vec<_> = usages.iter().map(Vec::as_slice).collect();
            let value = der(SEQUENCE, &usages);
            let mut usage = CustomExtension::from_oid_content(&[2, 5, 29, 37], value);
            usage.set_criticality(self.is_critical);
            params.custom_extensions.push(usage);
        }
        if let Some([begin, end]) = self.key_period {
            let limits = [der(0x80, &[begin.as_bytes()]), der(0x81, &[end.as_bytes()])];
            let value = der(SEQUENCE, &[&limits.concat()]);
            let period = CustomExtension::from_oid_content(&[2, 5, 29, 16], value);
            params.custom_extensions.push(period);
        }
        let certificate = params.self_signed(key).expect("a certificate");
        certificate.der().to_vec()
    }
}
