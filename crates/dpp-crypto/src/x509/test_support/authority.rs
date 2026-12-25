//! Certificates that issue each other, for the year 2028.

use chrono::{DateTime, TimeZone, Utc};
use der::Encode;
use der::asn1::ObjectIdentifier;
use rcgen::{
    BasicConstraints, CertificateParams, CustomExtension, DnType, IsCa, Issuer, KeyPair,
    KeyUsagePurpose, PublicKeyData, SignatureAlgorithm, SigningKey, date_time_ymd,
};

pub(crate) const TIME_STAMPING: ObjectIdentifier =
    ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");

pub(crate) struct Authority {
    params: CertificateParams,
    pub(crate) key: KeyPair,
    pub(crate) certificate: Vec<u8>,
}

fn params(name: &str) -> CertificateParams {
    let mut params = CertificateParams::default();
    params.distinguished_name.push(DnType::CommonName, name);
    params.not_before = date_time_ymd(2028, 1, 1);
    params.not_after = date_time_ymd(2028, 12, 31);
    params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    params.use_authority_key_identifier_extension = true;
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    params
}

fn time_stamping_alone() -> CustomExtension {
    let usage = [TIME_STAMPING].to_vec().to_der().expect("DER");
    let mut extension = CustomExtension::from_oid_content(&[2, 5, 29, 37], usage);
    extension.set_criticality(true);
    extension
}

fn key() -> KeyPair {
    KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).expect("a key")
}

/// A certificate that signs itself.
pub(crate) fn root(name: &str, change: impl FnOnce(&mut CertificateParams)) -> Authority {
    root_with(name, key(), change)
}

/// The same for a key that exists already.
pub(crate) fn root_with(
    name: &str,
    key: KeyPair,
    change: impl FnOnce(&mut CertificateParams),
) -> Authority {
    let mut params = params(name);
    change(&mut params);
    let certificate = params.self_signed(&key).expect("a certificate");
    Authority {
        certificate: certificate.der().to_vec(),
        params,
        key,
    }
}

impl Authority {
    /// A certificate for issuing that this one issues.
    pub(crate) fn issue(
        &self,
        name: &str,
        change: impl FnOnce(&mut CertificateParams),
    ) -> Authority {
        self.certify(name, key(), change)
    }

    /// The same for a key that exists already.
    pub(crate) fn certify(
        &self,
        name: &str,
        key: KeyPair,
        change: impl FnOnce(&mut CertificateParams),
    ) -> Authority {
        let mut params = params(name);
        change(&mut params);
        let issuer = Issuer::from_params(&self.params, &self.key);
        let certificate = params.signed_by(&key, &issuer).expect("a certificate");
        Authority {
            certificate: certificate.der().to_vec(),
            params,
            key,
        }
    }

    /// The same, with the key in its compressed form (RFC 5480 §2.2).
    pub(crate) fn certify_compressed(&self, name: &str, key: KeyPair) -> Authority {
        let params = params(name);
        let issuer = Issuer::from_params(&self.params, &self.key);
        let compressed = CompressedKey::of(&key);
        let certificate = params
            .signed_by(&compressed, &issuer)
            .expect("a certificate");
        Authority {
            certificate: certificate.der().to_vec(),
            params,
            key,
        }
    }

    /// The certificate of a time-stamping service that this one issues.
    pub(crate) fn service(&self, change: impl FnOnce(&mut CertificateParams)) -> Authority {
        self.issue("A service", |params| {
            params.is_ca = IsCa::ExplicitNoCa;
            params.key_usages = vec![KeyUsagePurpose::DigitalSignature];
            // Critical, as RFC 3161 §2.3 wants it.
            params.custom_extensions.push(time_stamping_alone());
            change(params);
        })
    }

    pub(crate) fn copy_of_key(&self) -> KeyPair {
        KeyPair::try_from(self.key.serialize_der()).expect("a key")
    }

    pub(crate) fn sign(&self, bytes: &[u8]) -> Vec<u8> {
        self.key.sign(bytes).expect("a signature")
    }
}

/// An elliptic curve key with one coordinate, and with the last bit of the other in front of it.
struct CompressedKey(Vec<u8>);

impl CompressedKey {
    fn of(key: &KeyPair) -> Self {
        let point = key.der_bytes();
        let form = 2 + point[point.len() - 1] % 2;
        Self([&[form], &point[1..=point.len() / 2]].concat())
    }
}

impl PublicKeyData for CompressedKey {
    fn der_bytes(&self) -> &[u8] {
        &self.0
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &rcgen::PKCS_ECDSA_P256_SHA256
    }
}

/// Noon on a day of June 2028.
pub(crate) fn june(day: u32) -> DateTime<Utc> {
    let time = Utc.with_ymd_and_hms(2028, 6, day, 12, 0, 0);
    time.single().expect("a time")
}
