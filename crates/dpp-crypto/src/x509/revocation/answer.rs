//! What one list or one response says about one certificate.

use std::time::Duration;

use chrono::{DateTime, Utc};

use super::reason::Revocation;
use crate::x509::X509Error;
use crate::x509::der_elements::malformed;

#[derive(Debug, Clone, Copy)]
pub(super) struct Answer {
    /// `None` if it was not revoked.
    pub(super) revocation: Option<Revocation>,
    /// When this was known to be so.
    pub(super) this_update: DateTime<Utc>,
    /// When there will be something newer.
    pub(super) next_update: Option<DateTime<Utc>>,
}

pub(super) fn date_time(since_1970: Duration) -> Result<DateTime<Utc>, X509Error> {
    let seconds = i64::try_from(since_1970.as_secs()).ok();
    let time = seconds.and_then(|seconds| DateTime::from_timestamp(seconds, 0));
    time.ok_or_else(|| malformed("a time in it is too late"))
}
