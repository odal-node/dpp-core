//! What RFC 5280 asks of a certificate wherever it stands.

use std::time::Duration;

use chrono::{DateTime, Utc};
use x509_cert::Certificate;
use x509_cert::ext::pkix::PrivateKeyUsagePeriod;

use super::error::X509Error;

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
