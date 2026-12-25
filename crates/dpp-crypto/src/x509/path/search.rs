//! The search for a path, from the certificate upwards.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use der::asn1::ObjectIdentifier;

use super::error::CertificatePathError;
use super::issuer::may_issue;
use crate::x509::certificate::{GivenCertificate, is_valid_at};

/// Counted with the certificate the path is for and with the anchor.
pub(super) const LONGEST_PATH: usize = 8;
/// How many certificates are tried as an issuer in one round. Whoever made the token chooses what
/// is in it, and certificates that all issue each other can be combined in more ways than can be
/// tried.
const MOST_TRIES: usize = 100;

/// The certificates from one that was asked about to a trust anchor.
///
/// It is made of a path the search has found, so having it means that the path was checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificatePath {
    certificates: Vec<Vec<u8>>,
}

impl CertificatePath {
    pub(crate) fn of(path: &[&GivenCertificate<'_>]) -> Self {
        let certificates = path.iter().map(|one| one.raw.to_vec()).collect();
        Self { certificates }
    }

    /// Each certificate in DER, and each issued by the one after it. The first is the one that
    /// was asked about, and the last is the anchor. They are the same if it is an anchor itself.
    #[must_use]
    pub fn certificates(&self) -> &[Vec<u8>] {
        &self.certificates
    }
}

pub(crate) struct Given<'a> {
    pub(crate) certificate: &'a [u8],
    /// Certificates of the caller that may help. Nobody has to vouch for them.
    pub(crate) more: &'a [Vec<u8>],
    /// The same from whoever made the token.
    pub(crate) in_token: &'a [Vec<u8>],
    pub(crate) anchors: &'a [Vec<u8>],
    /// What the certificate is for, as an extended key usage.
    pub(crate) usage: ObjectIdentifier,
    /// Every certificate of the path is valid at this time.
    pub(crate) at: DateTime<Utc>,
}

pub(crate) fn find_path(given: &Given<'_>) -> Result<CertificatePath, CertificatePathError> {
    find_path_that(given, |_| true)
}

/// Find a path that `is_wanted` takes. It sees each path that reaches an anchor, and the search
/// goes on with the others after each that it does not take. What is above an anchor is not looked
/// at.
///
/// It can see a path twice. [`CertificatePathError::TooMany`] says that there may be more paths
/// than it saw. Any other error is of the paths that reached no anchor, and says nothing about
/// those not taken.
pub(crate) fn find_path_that<'a>(
    given: &Given<'a>,
    mut is_wanted: impl FnMut(&[&GivenCertificate<'_>]) -> bool,
) -> Result<CertificatePath, CertificatePathError> {
    let own = GivenCertificate::read(given.certificate)?;
    // One that is there twice, or is an anchor as well, would give every path through it again.
    let mut seen = BTreeSet::new();
    let anchors = given.anchors.iter();
    let anchors = anchors.filter(|raw| seen.insert(raw.as_slice()));
    let anchors = anchors.map(|raw| GivenCertificate::read(raw));
    let anchors = anchors.collect::<Result<Vec<_>, _>>()?;
    let mut readable = |certificates: &'a [Vec<u8>]| {
        let new = certificates
            .iter()
            .filter(|raw| seen.insert(raw.as_slice()));
        // One that cannot be read is of no help, and does not spoil the ones that can.
        let new = new.filter_map(|raw| GivenCertificate::read(raw).ok());
        new.collect::<Vec<_>>()
    };
    let mut others = readable(given.more);
    let of_caller = others.len();
    others.extend(readable(given.in_token));

    let mut search = Search {
        anchors: &anchors,
        others: &[],
        usage: given.usage,
        at: given.at,
        is_wanted: &mut is_wanted,
        tries_left: 0,
        is_given_up: false,
        nearest: (0, CertificatePathError::NoIssuer),
    };
    search.check_alone(&own)?;
    let mut path = vec![&own];
    let is_anchor = anchors.iter().any(|anchor| anchor.raw == own.raw);
    // The certificates in the token could take up every try. So those of the caller have a round
    // of their own before.
    let is_found = (is_anchor && (search.is_wanted)(&path))
        || search.go_round(&others[..of_caller], &mut path)
        || (of_caller < others.len() && search.go_round(&others, &mut path));
    if is_found {
        return Ok(CertificatePath::of(&path));
    }
    if search.is_given_up {
        return Err(CertificatePathError::TooMany);
    }
    Err(search.nearest.1)
}

struct Search<'s, 'a, W> {
    anchors: &'s [GivenCertificate<'a>],
    others: &'s [GivenCertificate<'a>],
    usage: ObjectIdentifier,
    at: DateTime<Utc>,
    is_wanted: &'s mut W,
    tries_left: usize,
    /// Whether a round ended with more to try.
    is_given_up: bool,
    /// The length of the longest path that failed, and why it did.
    nearest: (usize, CertificatePathError),
}

impl<'s, 'a, W: FnMut(&[&GivenCertificate<'_>]) -> bool> Search<'s, 'a, W> {
    /// Search with the anchors and `others`. True if `path` is one that is wanted now.
    fn go_round(
        &mut self,
        others: &'s [GivenCertificate<'a>],
        path: &mut Vec<&'s GivenCertificate<'a>>,
    ) -> bool {
        self.others = others;
        self.tries_left = MOST_TRIES;
        self.climb(path)
    }

    /// Go on from the last certificate of `path`. True if `path` is one that is wanted now.
    fn climb(&mut self, path: &mut Vec<&'s GivenCertificate<'a>>) -> bool {
        self.note(path.len(), CertificatePathError::NoIssuer);
        let below = path[path.len() - 1];
        let anchors = self.anchors.iter().map(|issuer| (issuer, true));
        let others = self.others.iter().map(|issuer| (issuer, false));
        for (issuer, is_anchor) in anchors.chain(others) {
            let is_in_path = path.iter().any(|one| one.raw == issuer.raw);
            if issuer.subject() != below.issuer() || is_in_path {
                continue;
            }
            if path.len() == LONGEST_PATH {
                self.note(path.len(), CertificatePathError::TooLong);
                return false;
            }
            if self.tries_left == 0 {
                self.is_given_up = true;
                return false;
            }
            self.tries_left -= 1;
            if let Err(error) = self.check_issuer(issuer, path) {
                self.note(path.len(), error);
                continue;
            }
            path.push(issuer);
            let is_found = if is_anchor {
                (self.is_wanted)(path)
            } else {
                self.climb(path)
            };
            if is_found {
                return true;
            }
            path.pop();
        }
        false
    }

    fn check_issuer(
        &self,
        issuer: &GivenCertificate<'_>,
        path: &[&GivenCertificate<'_>],
    ) -> Result<(), CertificatePathError> {
        let between = path[1..].iter().filter(|one| !one.is_self_issued()).count();
        self.check_alone(issuer)?;
        may_issue(issuer, between, self.usage)?;
        Ok(path[path.len() - 1].check_signature(issuer)?)
    }

    fn check_alone(&self, certificate: &GivenCertificate<'_>) -> Result<(), CertificatePathError> {
        if !is_valid_at(&certificate.read, self.at) {
            return Err(CertificatePathError::OutsideValidity);
        }
        Ok(certificate.check_extensions()?)
    }

    /// A longer path is nearer to an answer. For one length, a reason to refuse an issuer says
    /// more than that there is none.
    fn note(&mut self, length: usize, error: CertificatePathError) {
        let (longest, known) = &self.nearest;
        if length > *longest || (length == *longest && *known == CertificatePathError::NoIssuer) {
            self.nearest = (length, error);
        }
    }
}
