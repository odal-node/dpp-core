//! Whether a certificate may issue the one below it (RFC 5280 §6.1.4, k to o).

use der::asn1::ObjectIdentifier;
use x509_cert::ext::pkix::{BasicConstraints, ExtendedKeyUsage, KeyUsage, PrivateKeyUsagePeriod};

use super::error::CertificatePathError;
use crate::x509::certificate::GivenCertificate;

const ANY_USAGE: ObjectIdentifier = ObjectIdentifier::new_unwrap("2.5.29.37.0");

/// `between` is how many certificates stand between this one and the certificate the path is
/// for. One that a service issued to itself does not count.
///
/// A certificate for issuing that states extended key usages has to state `usage` among them, or
/// `anyExtendedKeyUsage`, which is no limit (RFC 5280 §4.2.1.12). RFC 5280 leaves open what the
/// extension means there. Services use it to keep a certificate for one purpose from issuing for
/// another, and reading it as no limit would undo that.
///
/// An anchor is asked the same as any other issuer. RFC 5280 §6.1 takes it as it is given.
pub(super) fn may_issue(
    issuer: &GivenCertificate<'_>,
    between: usize,
    usage: ObjectIdentifier,
) -> Result<(), CertificatePathError> {
    use CertificatePathError::MayNotIssue;

    let Some(constraints) = issuer.extension::<BasicConstraints>()? else {
        return Err(MayNotIssue("it does not say that it may"));
    };
    if !constraints.ca {
        return Err(MayNotIssue("it says that it may not"));
    }
    let longest = constraints.path_len_constraint;
    if longest.is_some_and(|longest| between > usize::from(longest)) {
        return Err(MayNotIssue("the path below it is too long"));
    }
    // When a certificate was signed is not stated anywhere, so this cannot be held against it.
    if issuer.has_critical::<PrivateKeyUsagePeriod>() {
        let what = "a period for the key of an issuer";
        return Err(CertificatePathError::Unsupported(what.to_owned()));
    }
    let key_usage = issuer.extension::<KeyUsage>()?;
    if key_usage.is_some_and(|usage| !usage.key_cert_sign()) {
        return Err(MayNotIssue("its key is not for certificates"));
    }
    let is_for = |usages: ExtendedKeyUsage| {
        let mut usages = usages.0.iter();
        usages.any(|one| *one == usage || *one == ANY_USAGE)
    };
    if !issuer.extension()?.is_none_or(is_for) {
        return Err(MayNotIssue("it is for another purpose"));
    }
    Ok(())
}
