//! Reading a token, and checking what can be checked without a trust anchor.

use chrono::{DateTime, NaiveDateTime, Utc};
use der::asn1::ObjectIdentifier;
use der::{Decode, Encode, Tag};
use x509_cert::Certificate;
use x509_cert::ext::pkix::{ExtendedKeyUsage, KeyUsage, SubjectKeyIdentifier};

use super::error::{TimeStampTokenError, malformed};
use super::signed_data::SignedData;
use super::statement::TimeStampStatement;
use crate::x509::algorithm::{Hash, verify};
use crate::x509::certificate::{GivenCertificate, is_valid_at, may_sign_at};
use crate::x509::der_elements::{Element, context, only, refuse_critical};

/// `id-kp-timeStamping`.
pub(super) const TIME_STAMPING: ObjectIdentifier =
    ObjectIdentifier::new_unwrap("1.3.6.1.5.5.7.3.8");

/// Read a DER `TimeStampToken` and check that it is one for `stamped`.
///
/// Checked, in this order:
///
/// 1. The form: one signer, and the certificate of the signer in the token. A service puts it
///    there when the request asks for it (`certReq`).
/// 2. The signature, over the signed attributes, and through them over the stated time.
/// 3. The certificate: the signed part names it, by the attribute of RFC 2634 or the one of
///    RFC 5816, it is for time-stamping alone (RFC 3161 §2.3), its key is for signing if it says
///    what the key is for, and it has no critical extension that is not processed here.
/// 4. The stated time lies in the validity of the certificate, and in the shorter period for
///    signing if the certificate states one.
/// 5. The hash in the token is the one of `stamped`.
///
/// SHA-256, SHA-384 and SHA-512 are supported, with RSA (PKCS #1 v1.5 and PSS) and ECDSA on
/// P-256, P-384 and P-521, whose keys have to be uncompressed. The accuracy a service states is not
/// returned.
///
/// **A statement is not a trusted time.** See the [module](super).
///
/// # Errors
///
/// [`TimeStampTokenError`], for the first check the token does not pass.
pub fn read_time_stamp_token(
    token: &[u8],
    stamped: &[u8],
) -> Result<TimeStampStatement, TimeStampTokenError> {
    let signed = SignedData::read(token)?;
    let signer = &signed.signer;
    let info = TstInfo::read(signed.content)?;

    // Nobody signed the set of certificates. One that cannot be read is of no help, and does not
    // spoil the others. Of several that fit the signer, what was signed says which one it is.
    let certificates = signed.certificates.iter();
    let certificates = certificates.filter(|element| element.tag == Tag::Sequence);
    let named = signer.named_signer()?;
    let mut own = None;
    let mut others = Vec::new();
    for element in certificates {
        let Ok(certificate) = Certificate::from_der(element.raw) else {
            continue;
        };
        let fits = is_named(&certificate, &signer.names)?;
        if fits && (own.is_none() || named.is(element.raw)?) {
            others.extend(own.replace((element.raw, certificate)).map(|(raw, _)| raw));
        } else {
            others.push(element.raw);
        }
    }
    let (raw, certificate) =
        own.ok_or_else(|| malformed("the certificate of its signer is not in it"))?;

    let digest = Hash::named(signer.digest_algorithm)?.of(signed.content);
    if !signer.covers(&digest)? {
        return Err(TimeStampTokenError::Changed);
    }
    verify(
        certificate.tbs_certificate().subject_public_key_info(),
        &signer.signature_algorithm,
        Some(signer.digest_algorithm),
        &signer.signed_bytes(),
        signer.signature,
    )?;

    if !named.is(raw)? {
        return Err(TimeStampTokenError::CertificateNotNamed);
    }
    check_purpose(&certificate)?;
    GivenCertificate::read(raw)?.check_extensions()?;
    if !is_valid_at(&certificate, info.time) || !may_sign_at(&certificate, info.time)? {
        return Err(TimeStampTokenError::OutsideValidity);
    }

    if Hash::named(info.hash_algorithm)?.of(stamped) != info.hash {
        return Err(TimeStampTokenError::OtherBytes);
    }
    Ok(TimeStampStatement {
        time: info.time,
        policy: info.policy.to_string(),
        certificate: raw.to_vec(),
        other_certificates: others.into_iter().map(<[u8]>::to_vec).collect(),
    })
}

/// Whether `names`, the `SignerIdentifier`, is of `certificate`.
fn is_named(certificate: &Certificate, names: &Element<'_>) -> Result<bool, TimeStampTokenError> {
    const WHAT: &str = "its signer is not named";
    let own = certificate.tbs_certificate();
    if names.tag == Tag::Sequence {
        let [issuer, serial_number] = names.inside(Tag::Sequence, WHAT)?[..] else {
            return Err(malformed(WHAT));
        };
        return Ok(own.issuer().to_der()? == issuer.raw
            && own.serial_number().to_der()? == serial_number.raw);
    }
    // `[0]` around the octets of a subject key identifier.
    let identifier = own.get_extension::<SubjectKeyIdentifier>().ok().flatten();
    let is_identifier =
        matches!(names.tag, Tag::ContextSpecific { number, .. } if number.value() == 0);
    Ok(is_identifier && identifier.is_some_and(|(_, own)| own.0.as_bytes() == names.value))
}

/// RFC 3161 §2.3 on the extended key usage. The key usage is optional, and one that is there has
/// to go with it (RFC 5280 §4.2.1.12): a token is signed, by a key for signatures or for ones that
/// cannot be denied later.
fn check_purpose(certificate: &Certificate) -> Result<(), TimeStampTokenError> {
    let own = certificate.tbs_certificate();
    let purposes = own.get_extension::<ExtendedKeyUsage>()?;
    let is_for_it = purposes
        .is_some_and(|(is_critical, purposes)| is_critical && purposes.0 == [TIME_STAMPING]);
    let usage = own.get_extension::<KeyUsage>()?;
    let may_sign =
        usage.is_none_or(|(_, usage)| usage.digital_signature() || usage.non_repudiation());
    if is_for_it && may_sign {
        Ok(())
    } else {
        Err(TimeStampTokenError::NotForTimeStamping)
    }
}

/// The members of a `TSTInfo` (RFC 3161 §2.4.2) that are returned or checked.
struct TstInfo<'a> {
    policy: ObjectIdentifier,
    hash_algorithm: ObjectIdentifier,
    hash: &'a [u8],
    time: DateTime<Utc>,
}

impl<'a> TstInfo<'a> {
    fn read(content: &'a [u8]) -> Result<Self, TimeStampTokenError> {
        const WHAT: &str = "the time-stamp in it cannot be read";
        let members = only(content, WHAT)?.inside(Tag::Sequence, WHAT)?;
        let [
            version,
            policy,
            imprint,
            _serial_number,
            time,
            optional @ ..,
        ] = &members[..]
        else {
            return Err(malformed(WHAT));
        };
        if version.read::<u8>()? != 1 {
            return Err(TimeStampTokenError::Unsupported(
                "another version of TSTInfo".to_owned(),
            ));
        }
        let [algorithm, hash] = imprint.inside(Tag::Sequence, WHAT)?[..] else {
            return Err(malformed(WHAT));
        };
        let places: Option<Vec<_>> = optional
            .iter()
            .map(|one| place_after_time(one.tag))
            .collect();
        if !places.is_some_and(|places| places.is_sorted_by(|one, next| one < next)) {
            return Err(malformed(WHAT));
        }
        // Of these, only an extension can change the answer, if it is critical.
        for extensions in optional.iter().filter(|member| member.tag == context(1)) {
            refuse_critical(&extensions.inside(context(1), WHAT)?)?;
        }
        Ok(Self {
            policy: policy.read()?,
            hash_algorithm: algorithm.algorithm()?,
            hash: hash.octets(WHAT)?,
            time: general_time(time)?,
        })
    }
}

/// Where a member with `tag` stands among those that may follow the time: accuracy, ordering,
/// nonce, `[0]` the name of the service, and `[1]` extensions. Each may be there once.
fn place_after_time(tag: Tag) -> Option<usize> {
    let tags = [
        Tag::Sequence,
        Tag::Boolean,
        Tag::Integer,
        context(0),
        context(1),
    ];
    tags.iter().position(|one| *one == tag)
}

/// A `GeneralizedTime` as RFC 3161 §2.4.2 has it: `YYYYMMDDhhmmss`, perhaps a fraction of a second
/// without zeros at its end, and `Z`. The type of the `der` crate does not take fractions, and the
/// parser of `chrono` takes shorter numbers, spaces and a 61st second in any minute.
fn general_time(time: &Element<'_>) -> Result<DateTime<Utc>, TimeStampTokenError> {
    const WHAT: &str = "the time in it is not a time in UTC";
    if time.tag != Tag::GeneralizedTime {
        return Err(malformed(WHAT));
    }
    let text = std::str::from_utf8(time.value).map_err(|_| malformed(WHAT))?;
    let digits = text.strip_suffix('Z').unwrap_or_default();
    // Without a fraction there is no point either.
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, "1"));
    let is_number = |text: &str| !text.is_empty() && text.bytes().all(|one| one.is_ascii_digit());
    let is_fraction = is_number(fraction) && !fraction.ends_with('0');
    if whole.len() != 14 || whole.ends_with("60") || !is_number(whole) || !is_fraction {
        return Err(malformed(WHAT));
    }
    // `chrono` counts in nanoseconds, and leaves out what is smaller.
    if fraction.len() > 9 {
        let what = "a time in parts of a nanosecond";
        return Err(TimeStampTokenError::Unsupported(what.to_owned()));
    }
    let time = NaiveDateTime::parse_from_str(text, "%Y%m%d%H%M%S%.fZ");
    Ok(time.map_err(|_| malformed(WHAT))?.and_utc())
}
