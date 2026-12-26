//! One certificate, and what RFC 5280 asks of it wherever it stands in a path.

use std::collections::BTreeSet;
use std::time::Duration;

use chrono::{DateTime, Utc};
use der::asn1::{Ia5StringRef, ObjectIdentifier};
use der::oid::AssociatedOid;
use der::{Decode, Tag, Tagged};
use x509_cert::Certificate;
use x509_cert::ext::Extension;
use x509_cert::ext::pkix::{
    BasicConstraints, CertificatePolicies, ExtendedKeyUsage, KeyUsage, PrivateKeyUsagePeriod,
    SubjectAltName,
};
use x509_cert::name::Name;

use super::algorithm::verify;
use super::der_elements::{Element, elements, malformed, only};
use super::error::X509Error;

const fn oid(text: &str) -> ObjectIdentifier {
    ObjectIdentifier::new_unwrap(text)
}

const NAME_CONSTRAINTS: ObjectIdentifier = oid("2.5.29.30");
const QC_STATEMENTS: ObjectIdentifier = oid("1.3.6.1.5.5.7.1.3");
const POLICY_CONSTRAINTS: ObjectIdentifier = oid("2.5.29.36");

/// What may stand next to a policy (RFC 5280 §4.2.1.4): where to read more about it, and a notice
/// to show. Neither changes an answer.
const POLICY_ADDRESS: ObjectIdentifier = oid("1.3.6.1.5.5.7.2.1");
const POLICY_NOTICE: ObjectIdentifier = oid("1.3.6.1.5.5.7.2.2");

/// The statements that a certificate is qualified, under which law and with what behind it (ETSI
/// EN 319 412-5), and that a time-stamp is (ETSI EN 319 422, annex B). They are claims, and
/// nothing here passes them on, so they change no answer. `QcLimitValue` is not among them,
/// because it limits what a certificate is for. The last one is the arc of the one before, which
/// a service in the EU trusted lists writes in its place.
const CLAIMS: [ObjectIdentifier; 10] = [
    oid("0.4.0.1862.1.1"),
    oid("0.4.0.1862.1.3"),
    oid("0.4.0.1862.1.4"),
    oid("0.4.0.1862.1.5"),
    oid("0.4.0.1862.1.6"),
    oid("0.4.0.1862.1.7"),
    oid("0.4.0.1862.1.8"),
    oid("0.4.0.1862.1.9"),
    oid("0.4.0.19422.1.1"),
    oid("0.4.0.19422.1"),
];

/// The extensions that limit what comes below a certificate. RFC 5280 wants them critical, and
/// a certificate that has one without saying so is no reason to pass over the limit.
const LIMITS: [ObjectIdentifier; 2] = [NAME_CONSTRAINTS, POLICY_CONSTRAINTS];

/// Whether `time` lies in the validity of `certificate`. Its two limits belong to it (RFC 5280
/// §4.1.2.5), and a part of a second after the second one does not.
pub(crate) fn is_valid_at(certificate: &Certificate, time: DateTime<Utc>) -> bool {
    let validity = certificate.tbs_certificate().validity();
    let period = validity.not_before.to_unix_duration()..=validity.not_after.to_unix_duration();
    since_1970(time).is_some_and(|time| period.contains(&time))
}

/// Whether the key of `certificate` may sign at `time`, by the same rule. A certificate can state
/// a shorter period for that than its own validity (RFC 3280 §4.2.1.4), so that what was signed
/// can be checked for longer than anything can be signed.
pub(crate) fn may_sign_at(
    certificate: &Certificate,
    time: DateTime<Utc>,
) -> Result<bool, X509Error> {
    let period = certificate
        .tbs_certificate()
        .get_extension::<PrivateKeyUsagePeriod>()?;
    let Some((_, period)) = period else {
        return Ok(true);
    };
    let Some(time) = since_1970(time) else {
        return Ok(false);
    };
    let has_begun = period
        .not_before
        .is_none_or(|begin| begin.to_unix_duration() <= time);
    let has_ended = period
        .not_after
        .is_some_and(|end| end.to_unix_duration() < time);
    Ok(has_begun && !has_ended)
}

/// No certificate states a time before 1970.
fn since_1970(time: DateTime<Utc>) -> Option<Duration> {
    let seconds = u64::try_from(time.timestamp()).ok()?;
    Some(Duration::new(seconds, time.timestamp_subsec_nanos()))
}

/// A certificate, and its bytes as they were given.
pub(crate) struct GivenCertificate<'a> {
    pub(crate) raw: &'a [u8],
    pub(crate) read: Certificate,
    /// The part its issuer signed, and the `AlgorithmIdentifier` of that signature.
    signed: &'a [u8],
    algorithm: Element<'a>,
}

impl<'a> GivenCertificate<'a> {
    pub(crate) fn read(raw: &'a [u8]) -> Result<Self, X509Error> {
        const WHAT: &str = "it is not a certificate";
        let read = Certificate::from_der(raw)?;
        let [signed, algorithm, _signature] = only(raw, WHAT)?.inside(Tag::Sequence, WHAT)?[..]
        else {
            return Err(malformed(WHAT));
        };
        // RFC 5280 §4.1.1.2 and §4.2.
        if read.signature_algorithm() != read.tbs_certificate().signature() {
            return Err(malformed("it names two signature algorithms"));
        }
        let certificate = Self {
            raw,
            signed: signed.raw,
            algorithm,
            read,
        };
        let mut seen = BTreeSet::new();
        let mut extensions = certificate.extensions().iter();
        if !extensions.all(|extension| seen.insert(extension.extn_id)) {
            return Err(malformed("it has an extension twice"));
        }
        Ok(certificate)
    }

    pub(crate) fn subject(&self) -> &Name {
        self.read.tbs_certificate().subject()
    }

    pub(crate) fn issuer(&self) -> &Name {
        self.read.tbs_certificate().issuer()
    }

    pub(crate) fn has_extension(&self, id: ObjectIdentifier) -> bool {
        let mut extensions = self.extensions().iter();
        extensions.any(|extension| extension.extn_id == id)
    }

    /// Whether it says that it may issue certificates.
    pub(crate) fn is_for_issuing(&self) -> Result<bool, X509Error> {
        let constraints = self.extension::<BasicConstraints>()?;
        Ok(constraints.is_some_and(|constraints| constraints.ca))
    }

    pub(crate) fn extension<'e, T>(&'e self) -> Result<Option<T>, X509Error>
    where
        T: Decode<'e, Error = der::Error> + AssociatedOid,
    {
        let extension = self.read.tbs_certificate().get_extension::<T>()?;
        Ok(extension.map(|(_, extension)| extension))
    }

    pub(crate) fn has_critical<T: AssociatedOid>(&self) -> bool {
        let mut extensions = self.extensions().iter();
        extensions.any(|extension| extension.extn_id == T::OID && extension.critical)
    }

    /// Verify a signature that the key of this certificate made.
    pub(crate) fn check_signed(
        &self,
        algorithm: &Element<'_>,
        signed: &[u8],
        signature: &[u8],
    ) -> Result<(), X509Error> {
        let key = self.read.tbs_certificate().subject_public_key_info();
        verify(key, algorithm, None, signed, signature)
    }

    pub(crate) fn is_self_issued(&self) -> bool {
        self.subject() == self.issuer()
    }

    fn extensions(&self) -> &[Extension] {
        let extensions = self.read.tbs_certificate().extensions();
        extensions.map_or(&[], Vec::as_slice)
    }

    /// Refuse an extension that could change the answer and is not processed here.
    pub(crate) fn check_extensions(&self) -> Result<(), X509Error> {
        for extension in self.extensions() {
            let id = extension.extn_id;
            let is_processed = match (id, extension.critical) {
                _ if LIMITS.contains(&id) => false,
                (_, false) => true,
                (QC_STATEMENTS, true) => has_claims_only(extension)?,
                (CertificatePolicies::OID, true) => has_known_qualifiers_only(extension)?,
                (_, true) => is_understood(extension)?,
            };
            if !is_processed {
                return Err(X509Error::Unsupported(format!("the extension {id}")));
            }
        }
        Ok(())
    }

    /// Verify the signature on this certificate with the key of `issuer`.
    pub(crate) fn check_signature(&self, issuer: &Self) -> Result<(), X509Error> {
        const WHAT: &str = "its signature is not whole octets";
        let signature = self.read.signature().as_bytes();
        let signature = signature.ok_or_else(|| malformed(WHAT))?;
        issuer.check_signed(&self.algorithm, self.signed, signature)
    }
}

/// Whether a critical `extension` is one that this module knows, which then has to be readable.
///
/// A path is not searched for a name or a policy, so a name or a policy that a certificate states
/// takes nothing away from it. When a key may sign ([`may_sign_at`]) is for whoever reads what it
/// signed.
fn is_understood(extension: &Extension) -> Result<bool, X509Error> {
    let value = extension.extn_value.as_bytes();
    let read = match extension.extn_id {
        PrivateKeyUsagePeriod::OID => PrivateKeyUsagePeriod::from_der(value).map(drop),
        KeyUsage::OID => KeyUsage::from_der(value).map(drop),
        SubjectAltName::OID => SubjectAltName::from_der(value).map(drop),
        BasicConstraints::OID => BasicConstraints::from_der(value).map(drop),
        ExtendedKeyUsage::OID => ExtendedKeyUsage::from_der(value).map(drop),
        _ => return Ok(false),
    };
    Ok(read.map(|()| true)?)
}

/// Whether every qualifier of a policy is a [`POLICY_ADDRESS`] or a [`POLICY_NOTICE`]. RFC 5280
/// §4.2.1.4 wants a certificate with another one refused if the extension is critical.
fn has_known_qualifiers_only(extension: &Extension) -> Result<bool, X509Error> {
    let policies = CertificatePolicies::from_der(extension.extn_value.as_bytes())?.0;
    let policies = policies.iter();
    for one in policies.flat_map(|policy| policy.policy_qualifiers.iter().flatten()) {
        let Some(value) = &one.qualifier else {
            return Ok(false);
        };
        match (one.policy_qualifier_id, value.tag()) {
            (POLICY_ADDRESS, Tag::Ia5String) => {
                value.decode_as::<Ia5StringRef<'_>>()?;
            }
            // `UserNotice` of the `x509-cert` crate has a time where RFC 5280 has a reference.
            (POLICY_NOTICE, Tag::Sequence) => {
                elements(value.value())?;
            }
            _ => return Ok(false),
        }
    }
    Ok(true)
}

/// Whether `QCStatements` (RFC 3739 §3.2.6) are all among [`CLAIMS`]. If the extension is
/// critical, each of the statements is.
fn has_claims_only(extension: &Extension) -> Result<bool, X509Error> {
    const WHAT: &str = "the statements in it cannot be read";
    let statements = only(extension.extn_value.as_bytes(), WHAT)?;
    for statement in statements.inside(Tag::Sequence, WHAT)? {
        let members = statement.inside(Tag::Sequence, WHAT)?;
        let id = members.first().ok_or_else(|| malformed(WHAT))?.read()?;
        if !CLAIMS.contains(&id) {
            return Ok(false);
        }
    }
    Ok(true)
}
