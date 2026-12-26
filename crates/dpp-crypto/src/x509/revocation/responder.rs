//! An OCSP response (RFC 6960).

use chrono::{DateTime, Utc};
use der::asn1::{GeneralizedTime, ObjectIdentifier};
use der::{Encode, Tag, TagNumber};
use sha1::Sha1;
use sha2::Digest;
use x509_cert::ext::pkix::{CrlReason, ExtendedKeyUsage, KeyUsage};

use super::answer::{Answer, date_time};
use super::reason::Revocation;
use crate::x509::X509Error;
use crate::x509::algorithm::Hash;
use crate::x509::certificate::{GivenCertificate, is_valid_at, may_sign_at};
use crate::x509::der_elements::{Element, context, malformed, only, refuse_critical};

const BASIC: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.48.1.1");
const OCSP_SIGNING: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.9");
const NO_CHECK: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.48.1.5");
const SHA_1: ObjectIdentifier = ObjectIdentifier::new_unwrap("1.3.14.3.2.26");

/// How many certificates in a response are tried as the one of its responder.
const MOST_RESPONDERS: usize = 5;

/// What the response `raw` says about `certificate`, which `issuer` issued. It can say something
/// more than once, or nothing. The response has to come from the issuer, or from a responder that
/// the issuer certified for it.
pub(super) fn read_response(
    raw: &[u8],
    certificate: &GivenCertificate<'_>,
    issuer: &GivenCertificate<'_>,
    at: DateTime<Utc>,
) -> Result<Vec<Answer>, X509Error> {
    const WHAT: &str = "it is not an OCSP response";
    // Every status but `successful` (0) comes without a response.
    let [status, outer] = only(raw, WHAT)?.inside(Tag::Sequence, WHAT)?[..] else {
        return Err(malformed("the responder did not answer"));
    };
    if status.raw != [0x0a, 1, 0] || outer.tag != context(0) {
        return Err(malformed(WHAT));
    }
    let [kind, response] = only(outer.value, WHAT)?.inside(Tag::Sequence, WHAT)?[..] else {
        return Err(malformed(WHAT));
    };
    if kind.read::<ObjectIdentifier>()? != BASIC {
        return Err(X509Error::Unsupported(
            "another kind of response".to_owned(),
        ));
    }
    let response = only(response.octets(WHAT)?, WHAT)?.inside(Tag::Sequence, WHAT)?;
    let [data, algorithm, signature, certificates @ ..] = &response[..] else {
        return Err(malformed(WHAT));
    };
    let signed = Signed {
        algorithm,
        bytes: data.raw,
        signature: signature.whole_bits(WHAT)?,
    };
    let content = ResponseData::read(data)?;
    let certificates = match certificates {
        [] => Vec::new(),
        [set] if set.tag == context(0) => only(set.value, WHAT)?.inside(Tag::Sequence, WHAT)?,
        _ => return Err(malformed(WHAT)),
    };
    let can_clear = signed.check(issuer, &certificates, content.produced_at, at)?;
    content.answers_for(certificate, issuer, can_clear)
}

struct Signed<'a> {
    algorithm: &'a Element<'a>,
    bytes: &'a [u8],
    signature: &'a [u8],
}

impl Signed<'_> {
    fn is_signed_by(&self, signer: &GivenCertificate<'_>) -> bool {
        let checked = signer.check_signed(self.algorithm, self.bytes, self.signature);
        checked.is_ok()
    }

    /// RFC 6960 §4.2.2.2. The certificate of a responder is valid when it answered.
    ///
    /// True if it is valid `at` the time to judge by as well, so that the response can say that a
    /// certificate is good. Responders have a new certificate every few weeks, and one from
    /// later still says that a certificate was revoked. Nobody signed which certificates come with
    /// a response, so one that is of no use does not spoil the others.
    fn check(
        &self,
        issuer: &GivenCertificate<'_>,
        certificates: &[Element<'_>],
        produced_at: DateTime<Utc>,
        at: DateTime<Utc>,
    ) -> Result<bool, X509Error> {
        if self.is_signed_by(issuer) {
            return Ok(true);
        }
        let mut is_signed = false;
        for certificate in certificates.iter().take(MOST_RESPONDERS) {
            let Ok(responder) = GivenCertificate::read(certificate.raw) else {
                continue;
            };
            let may_respond = may_respond(&responder, issuer, produced_at).unwrap_or(false);
            if may_respond && self.is_signed_by(&responder) {
                if is_valid_at(&responder.read, at) {
                    return Ok(true);
                }
                is_signed = true;
            }
        }
        if is_signed {
            Ok(false)
        } else {
            Err(X509Error::BrokenSignature)
        }
    }
}

/// Whether `issuer` certified `responder` for the answers it gives at `time`.
///
/// A responder could be revoked itself. Only one whose issuer says that this need not be looked
/// up is accepted, which is what the extension `id-pkix-ocsp-nocheck` is for.
fn may_respond(
    responder: &GivenCertificate<'_>,
    issuer: &GivenCertificate<'_>,
    time: DateTime<Utc>,
) -> Result<bool, X509Error> {
    let usages = responder.extension::<ExtendedKeyUsage>()?;
    let is_for_it = usages.is_some_and(|usages| usages.0.contains(&OCSP_SIGNING));
    let key_usage = responder.extension::<KeyUsage>()?;
    let may_sign = key_usage.is_none_or(|usage| usage.digital_signature());
    Ok(is_for_it
        && may_sign
        && is_valid_at(&responder.read, time)
        && may_sign_at(&responder.read, time)?
        && responder.has_extension(NO_CHECK)
        && responder.issuer() == issuer.subject()
        && responder.check_extensions().is_ok()
        && responder.check_signature(issuer).is_ok())
}

struct ResponseData<'a> {
    produced_at: DateTime<Utc>,
    responses: Vec<Element<'a>>,
}

impl<'a> ResponseData<'a> {
    fn read(data: &Element<'a>) -> Result<Self, X509Error> {
        const WHAT: &str = "the data in the OCSP response cannot be read";
        let members = data.inside(Tag::Sequence, WHAT)?;
        // `[0]` is the version, which is left out where it is the first, and there is no other.
        if members.first().is_some_and(|first| first.tag == context(0)) {
            return Err(X509Error::Unsupported("another version of OCSP".to_owned()));
        }
        let [_responder, produced_at, responses, extensions @ ..] = &members[..] else {
            return Err(malformed(WHAT));
        };
        for extensions in extensions {
            let list = extensions.inside(context(1), WHAT)?;
            let [list] = list[..] else {
                return Err(malformed(WHAT));
            };
            refuse_critical(&list.inside(Tag::Sequence, WHAT)?)?;
        }
        Ok(Self {
            produced_at: general_time(produced_at)?,
            responses: responses.inside(Tag::Sequence, WHAT)?,
        })
    }

    fn answers_for(
        &self,
        certificate: &GivenCertificate<'_>,
        issuer: &GivenCertificate<'_>,
        can_clear: bool,
    ) -> Result<Vec<Answer>, X509Error> {
        const WHAT: &str = "an answer in the OCSP response cannot be read";
        let mut answers = Vec::new();
        for response in &self.responses {
            let members = response.inside(Tag::Sequence, WHAT)?;
            let [id, status, this_update, optional @ ..] = &members[..] else {
                return Err(malformed(WHAT));
            };
            if !is_about(id, certificate, issuer)? {
                continue;
            }
            let mut next_update = None;
            for member in optional {
                if member.tag == context(0) {
                    next_update = Some(general_time(&only(member.value, WHAT)?)?);
                } else {
                    let list = only(member.value, WHAT)?;
                    refuse_critical(&list.inside(Tag::Sequence, WHAT)?)?;
                }
            }
            let revocation = match Status::read(status)? {
                Status::Good if can_clear => None,
                Status::Revoked(revocation) => Some(revocation),
                Status::Good | Status::Unknown => continue,
            };
            answers.push(Answer {
                revocation,
                this_update: general_time(this_update)?,
                next_update,
            });
        }
        Ok(answers)
    }
}

/// Whether `id`, a `CertID`, is of `certificate`. It names the issuer by two hashes, for which
/// services still use SHA-1. The signature on the response decides whether it is genuine, and
/// these only say which certificate it is about.
fn is_about(
    id: &Element<'_>,
    certificate: &GivenCertificate<'_>,
    issuer: &GivenCertificate<'_>,
) -> Result<bool, X509Error> {
    const WHAT: &str = "a certificate in the OCSP response is not named";
    let [algorithm, name, key, serial_number] = id.inside(Tag::Sequence, WHAT)?[..] else {
        return Err(malformed(WHAT));
    };
    let algorithm = algorithm.algorithm()?;
    let hash = |bytes: &[u8]| match algorithm {
        SHA_1 => Ok(Sha1::digest(bytes).to_vec()),
        _ => Hash::named(algorithm).map(|hash| hash.of(bytes)),
    };
    let own = certificate.read.tbs_certificate();
    let issuer_key = issuer.read.tbs_certificate().subject_public_key_info();
    Ok(own.serial_number().to_der()? == serial_number.raw
        && hash(&certificate.issuer().to_der()?)? == name.octets(WHAT)?
        && hash(issuer_key.subject_public_key.raw_bytes())? == key.octets(WHAT)?)
}

/// A `CertStatus`.
enum Status {
    Good,
    Revoked(Revocation),
    /// The responder does not know the certificate, which is no answer.
    Unknown,
}

impl Status {
    fn read(status: &Element<'_>) -> Result<Self, X509Error> {
        const WHAT: &str = "a status in the OCSP response cannot be read";
        let simple = |number| Tag::ContextSpecific {
            constructed: false,
            number: TagNumber(number),
        };
        if status.value.is_empty() && status.tag == simple(0) {
            return Ok(Self::Good);
        }
        if status.value.is_empty() && status.tag == simple(2) {
            return Ok(Self::Unknown);
        }
        let (time, reason) = match status.inside(context(1), WHAT)?[..] {
            [time] => (time, None),
            [time, reason] if reason.tag == context(0) => {
                let reason = only(reason.value, WHAT)?.read::<CrlReason>()?;
                (time, Some(reason.into()))
            }
            _ => return Err(malformed(WHAT)),
        };
        Ok(Self::Revoked(Revocation {
            time: general_time(&time)?,
            reason,
        }))
    }
}

fn general_time(time: &Element<'_>) -> Result<DateTime<Utc>, X509Error> {
    date_time(time.read::<GeneralizedTime>()?.to_unix_duration())
}
