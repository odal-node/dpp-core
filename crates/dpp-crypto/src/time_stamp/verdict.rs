//! Whether the time in a token holds, with everything the caller knows about its service.

use chrono::{DateTime, Utc};

use super::statement::TimeStampStatement;
use crate::x509::certificate::GivenCertificate;
use crate::x509::path::{CertificatePath, CertificatePathError, find_path_that};
use crate::x509::revocation::{
    CLOCK_ALLOWANCE, Revocation, RevocationData, Standing, standing_of, worst_of,
};

/// Whether the time in a token holds.
///
/// The last of the three must not be read as either of the others: it says that something is
/// missing, and names it.
///
/// ETSI EN 319 102-1 §5.1.3 has three answers as well, and one difference matters. If the
/// certificate of the service was revoked for a stolen key, or for no stated reason, ETSI leaves
/// it open until something else proves that the token is older. This follows RFC 3161 §4, by which
/// such a token does not count.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[must_use]
pub enum TimeStampVerdict {
    /// The certificate of the service leads to a trust anchor, and no certificate on the way
    /// was revoked in a way that touches this token.
    Holds(CertificatePath),
    /// The certificate of the service was revoked, and the token does not count for it.
    DoesNotHold(Revocation),
    /// What was given does not decide it.
    Undetermined(Undetermined),
}

/// What is missing for a verdict. If it is more than one thing, one of them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Undetermined {
    /// The token states a time after the one to judge by.
    #[error("the stated time is in the future")]
    InTheFuture,
    /// The certificate of the service was not followed to a trust anchor.
    #[error("no path to a trust anchor: {0}")]
    NoPath(#[from] CertificatePathError),
    /// One path holds, and there are too many to look at all of them. Another one could show that
    /// the service was revoked. Whoever made the token chose the certificates in it, and can fill
    /// it with them for that.
    #[error("there are too many paths to a trust anchor to look at them all")]
    TooManyPaths,
    /// No revocation data covers a certificate of the path.
    #[error("no revocation data for a certificate")]
    NoRevocationData,
    /// The revocation data for a certificate of the path is too old.
    #[error("the revocation data for a certificate is too old")]
    RevocationDataTooOld,
    /// All revocation data for a certificate of the path is from later than the time to judge by.
    #[error("the revocation data for a certificate is from after the time to judge by")]
    RevocationDataTooNew,
    /// A certificate of the path is suspended. It is either revoked or comes back.
    #[error("a certificate is on hold")]
    OnHold,
    /// An issuer on the path was revoked.
    #[error("the certificate of an issuer was revoked")]
    IssuerRevoked(Revocation),
}

impl TimeStampStatement {
    /// Judge the token with trust anchors and revocation data.
    ///
    /// `more`, `anchors` and `at` are those of [`find_path`](Self::find_path). Every certificate
    /// of the path below the anchor needs data in `revocation`, and no data is needed for the
    /// anchor, which is the caller's to watch. If the caller trusts the certificate of the
    /// service itself, that is all there is to look at.
    ///
    /// The token and the data are from before `at`, or at most five minutes after it, since clocks
    /// differ. Data from later cannot say that a certificate is good, and it can say that one was
    /// revoked.
    ///
    /// Where more than one path leads to an anchor, a revocation of the service on any of them
    /// counts. Else one path that holds is enough, if all of them could be looked at. A path has
    /// eight certificates at most, with those of the service and the anchor. A longer one is passed
    /// over, and the answer does not say so if there is another.
    ///
    /// # A service that was revoked
    ///
    /// Its older tokens can still hold (RFC 3161 §4). They do where the revocation states the
    /// reason `unspecified`, `affiliationChanged`, `superseded` or `cessationOfOperation`, and
    /// the token is from before it. With `keyCompromise`, or without a reason, no token of that
    /// key holds, whatever time it states. The RFC names no other reason, and any other counts
    /// like `keyCompromise`.
    ///
    /// If the data has several revocations of the service, the worst reason and the earliest time
    /// count. One that states no reason takes it from another of the same time, and is else as bad
    /// as any.
    pub fn judge(
        &self,
        more: &[Vec<u8>],
        anchors: &[Vec<u8>],
        revocation: &RevocationData<'_>,
        at: DateTime<Utc>,
    ) -> TimeStampVerdict {
        if self.time - at > CLOCK_ALLOWANCE {
            return TimeStampVerdict::Undetermined(Undetermined::InTheFuture);
        }
        // Every path is looked at, so that the answer does not depend on which one comes first. An
        // issuer can have two certificates for one key, and only one of them may be for lists.
        let (mut revocations, mut holds, mut missing) = (Vec::new(), None, None);
        let found = find_path_that(&self.given(more, anchors, at), |path| {
            match self.judge_path(path, revocation, at) {
                TimeStampVerdict::DoesNotHold(revocation) => revocations.push(revocation),
                TimeStampVerdict::Holds(path) => {
                    holds.get_or_insert(path);
                }
                TimeStampVerdict::Undetermined(what) => {
                    missing.get_or_insert(what);
                }
            }
            // The caller trusts the service itself, and any other path is about who else does.
            path.len() == 1
        });
        if let Some(worst) = worst_of(&revocations) {
            return TimeStampVerdict::DoesNotHold(worst);
        }
        let missing = match (holds, missing, found) {
            (Some(_), _, Err(CertificatePathError::TooMany)) => Undetermined::TooManyPaths,
            (Some(path), _, _) => return TimeStampVerdict::Holds(path),
            (None, Some(missing), _) => missing,
            (None, None, found) => found.err().unwrap_or(CertificatePathError::NoIssuer).into(),
        };
        TimeStampVerdict::Undetermined(missing)
    }

    /// `path` goes from the service to the anchor.
    fn judge_path(
        &self,
        path: &[&GivenCertificate<'_>],
        data: &RevocationData<'_>,
        at: DateTime<Utc>,
    ) -> TimeStampVerdict {
        for (place, pair) in path.windows(2).enumerate() {
            let is_service = place == 0;
            let missing = match standing_of(pair[0], pair[1], data, at) {
                Standing::Good => continue,
                Standing::Revoked(revocation) if is_service => {
                    if self.is_untouched_by(&revocation) {
                        continue;
                    }
                    return TimeStampVerdict::DoesNotHold(revocation);
                }
                Standing::Revoked(revocation) => Undetermined::IssuerRevoked(revocation),
                Standing::OnHold => Undetermined::OnHold,
                Standing::TooOld => Undetermined::RevocationDataTooOld,
                Standing::TooNew => Undetermined::RevocationDataTooNew,
                Standing::NoData => Undetermined::NoRevocationData,
            };
            return TimeStampVerdict::Undetermined(missing);
        }
        TimeStampVerdict::Holds(CertificatePath::of(path))
    }

    /// RFC 3161 §4, 1 and 2.
    fn is_untouched_by(&self, revocation: &Revocation) -> bool {
        let is_harmless = revocation.reason.is_some_and(|reason| reason.is_harmless());
        is_harmless && self.time < revocation.time
    }
}
