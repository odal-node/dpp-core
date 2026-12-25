//! A certificate revocation list (RFC 5280 §5 and §6.3).

use der::Decode;
use der::asn1::ObjectIdentifier;
use der::oid::AssociatedOid;
use x509_cert::crl::RevokedCert;
use x509_cert::ext::Extension;
use x509_cert::ext::pkix::crl::dp::{DistributionPoint, IssuingDistributionPoint};
use x509_cert::ext::pkix::name::DistributionPointName;
use x509_cert::ext::pkix::{CrlDistributionPoints, CrlReason, KeyUsage};
use x509_cert::time::Time;

use super::answer::{Answer, date_time};
use super::certificate_list::CertificateList;
use super::reason::Revocation;
use crate::x509::X509Error;
use crate::x509::certificate::{GivenCertificate, is_valid_at};
use crate::x509::der_elements::malformed;

const DELTA: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.29.27");

/// What the list `raw` says about `certificate`, which `issuer` issued. An issuer that names it
/// more than once gives an answer each time.
///
/// The list has to come from the issuer itself. One that another party signs for the issuer is
/// not supported.
///
/// To say that the certificate is good, the list has to be complete for it and from within the
/// validity of the issuer, whose key has to be for lists. Any other, such as one that only names
/// changes or one for some reasons only, still says that a certificate was revoked if it names it.
///
/// So a revocation does not depend on which certificate of the issuer is at hand. It can have
/// several for one key, and whoever made a token chooses which of them comes with it.
pub(super) fn read_list(
    raw: &[u8],
    certificate: &GivenCertificate<'_>,
    issuer: &GivenCertificate<'_>,
) -> Result<Vec<Answer>, X509Error> {
    let list = CertificateList::read(raw)?;
    if list.issuer != *certificate.issuer() {
        return Err(malformed("it is not a list of the issuer"));
    }
    let is_complete = is_complete_for(certificate, &list.extensions)?;

    issuer.check_signed(&list.algorithm, list.signed, list.signature)?;
    // Without the extension nothing says that the key is for lists (RFC 10007 §4).
    let usage = issuer.extension::<KeyUsage>()?;
    let is_for_lists = usage.is_some_and(|usage| usage.crl_sign());

    let time = |time: Time| date_time(time.to_unix_duration());
    let this_update = time(list.this_update)?;
    let mut can_clear = is_complete && is_for_lists && is_valid_at(&issuer.read, this_update);
    let serial_number = certificate.read.tbs_certificate().serial_number();
    let next_update = list.next_update.map(time).transpose()?;
    let answer = |revocation| Answer {
        revocation,
        this_update,
        next_update,
    };
    let mut answers = Vec::new();
    for entry in &list.entries {
        let reason = reason_of(entry)?;
        if entry.serial_number != *serial_number {
            continue;
        }
        // An entry for taking another one back, which only a list of changes has (RFC 5280
        // §5.3.1). Whether the certificate is revoked is not to be known from it.
        if reason == Some(CrlReason::RemoveFromCRL) {
            can_clear = false;
            continue;
        }
        answers.push(answer(Some(Revocation {
            time: time(entry.revocation_date)?,
            reason: reason.map(Into::into),
        })));
    }
    if answers.is_empty() && can_clear {
        answers.push(answer(None));
    }
    Ok(answers)
}

/// RFC 5280 §5.3: a list with a critical extension on any entry that is not understood says
/// nothing about any certificate.
fn reason_of(entry: &RevokedCert) -> Result<Option<CrlReason>, X509Error> {
    let mut reason = None;
    for extension in entry.crl_entry_extensions.iter().flatten() {
        if extension.extn_id == CrlReason::OID {
            reason = Some(CrlReason::from_der(extension.extn_value.as_bytes())?);
        } else if extension.critical {
            return Err(unsupported(extension));
        }
    }
    Ok(reason)
}

/// Whether a list with `extensions` would name `certificate` if it was revoked (RFC 5280 §6.3.3,
/// b). It is an error if the list is not understood, or is for another kind of certificate.
fn is_complete_for(
    certificate: &GivenCertificate<'_>,
    extensions: &[Extension],
) -> Result<bool, X509Error> {
    let mut is_complete = true;
    let mut name = None;
    for extension in extensions {
        if extension.extn_id == IssuingDistributionPoint::OID {
            let scope = IssuingDistributionPoint::from_der(extension.extn_value.as_bytes())?;
            if scope.indirect_crl {
                return Err(unsupported(extension));
            }
            let is_for_issuing = certificate.is_for_issuing()?;
            let is_other_kind = scope.only_contains_attribute_certs
                || (scope.only_contains_user_certs && is_for_issuing)
                || (scope.only_contains_ca_certs && !is_for_issuing);
            if is_other_kind {
                return Err(malformed("it is a list for other certificates"));
            }
            is_complete &= scope.only_some_reasons.is_none();
            name = scope.distribution_point;
        } else if extension.extn_id == DELTA {
            is_complete = false;
        } else if extension.critical {
            return Err(unsupported(extension));
        }
    }
    // Even a list that turns out not to be complete can name the certificate.
    let is_for_it = is_for_all_reasons(certificate, name.as_ref()).unwrap_or(false);
    Ok(is_complete && is_for_it)
}

/// Whether `certificate` points to a list with the name `list`, for every reason there is.
///
/// A certificate can say that a list is for some reasons only, and the list does not have to
/// repeat it (RFC 5280 §6.3.3, d3). One without a name can be from any point the certificate has.
fn is_for_all_reasons(
    certificate: &GivenCertificate<'_>,
    list: Option<&DistributionPointName>,
) -> Result<bool, X509Error> {
    let points = certificate.extension::<CrlDistributionPoints>()?;
    let points = points.map(|points| points.0).unwrap_or_default();
    if points.is_empty() {
        return Ok(list.is_none());
    }
    let mut for_all = points.iter().filter(|point| point.reasons.is_none());
    Ok(for_all.any(|point| list.is_none_or(|list| is_named(point, list))))
}

/// Whether `point` has one of the names in `list`.
fn is_named(point: &DistributionPoint, list: &DistributionPointName) -> bool {
    match (&point.distribution_point, list) {
        (Some(DistributionPointName::FullName(own)), DistributionPointName::FullName(list)) => {
            own.iter().any(|name| list.contains(name))
        }
        (Some(own), list) => own == list,
        (None, _) => false,
    }
}

fn unsupported(extension: &Extension) -> X509Error {
    X509Error::Unsupported(format!("the extension {}", extension.extn_id))
}
