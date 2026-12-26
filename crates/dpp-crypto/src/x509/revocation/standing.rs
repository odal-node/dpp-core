//! What all the data together says about one certificate.

use std::collections::BTreeSet;

use chrono::{DateTime, TimeDelta, Utc};

use super::answer::Answer;
use super::list::read_list;
use super::reason::{Revocation, RevocationReason};
use super::responder::read_response;
use crate::x509::certificate::GivenCertificate;

/// Revocation data the caller has, and how old it may be.
///
/// Data that is not about a certificate in question, or cannot be used, is passed over. It can
/// be handed over as it was found. Where several say something about one certificate, the newest
/// that is not too old counts, and a revocation counts from any of them. That is so even for data
/// that is not enough to say that a certificate is good, such as a list that only names changes.
#[derive(Debug, Clone, Copy, Default)]
pub struct RevocationData<'a> {
    /// Certificate revocation lists in DER (RFC 5280 §5).
    pub lists: &'a [Vec<u8>],
    /// OCSP responses in DER (RFC 6960).
    pub responses: &'a [Vec<u8>],
    /// The greatest age of data that is still taken, counted from its `thisUpdate`.
    ///
    /// Without it the data says itself how long it counts, by its `nextUpdate`, and data that
    /// does not say so is too old. With it, data is still not taken after its `nextUpdate`.
    pub longest_age: Option<TimeDelta>,
}

/// How far the clock of whoever made the data, or the token, may be ahead. OpenSSL allows the same
/// for the data.
pub(crate) const CLOCK_ALLOWANCE: TimeDelta = TimeDelta::minutes(5);

/// How a certificate stands with whoever issued it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing {
    Good,
    Revoked(Revocation),
    OnHold,
    /// All data about it is too old, or from later than the time to judge by.
    TooOld,
    /// All data about it is from later than the time to judge by.
    TooNew,
    /// There is no data about it.
    NoData,
}

pub(crate) fn standing_of(
    certificate: &GivenCertificate<'_>,
    issuer: &GivenCertificate<'_>,
    data: &RevocationData<'_>,
    at: DateTime<Utc>,
) -> Standing {
    let lists = data.lists.iter();
    let lists = lists.filter_map(|raw| read_list(raw, certificate, issuer).ok());
    let responses = data.responses.iter();
    let responses = responses.filter_map(|raw| read_response(raw, certificate, issuer, at).ok());
    let answers: Vec<_> = lists.chain(responses).flatten().collect();

    // A certificate that was suspended can come back, and one that was revoked cannot. That it
    // was is as true in old data, and in data from later.
    let revocations = answers.iter().filter_map(|answer| answer.revocation);
    if let Some(worst) = worst_of(&revocations.collect::<Vec<_>>()) {
        return Standing::Revoked(worst);
    }
    let is_from_later = |answer: &Answer| answer.this_update > at + CLOCK_ALLOWANCE;
    let that_count = answers
        .iter()
        .filter(|answer| !is_from_later(answer) && is_fresh(answer, data.longest_age, at));
    let Some(newest) = that_count.map(|answer| answer.this_update).max() else {
        return match &answers[..] {
            [] => Standing::NoData,
            all if all.iter().all(is_from_later) => Standing::TooNew,
            _ => Standing::TooOld,
        };
    };
    // Data that does not count cannot say that a certificate is good, and it still can be the
    // latest that was heard of a suspension.
    let is_on_hold = answers
        .iter()
        .any(|answer| answer.revocation.is_some() && answer.this_update >= newest);
    if is_on_hold {
        Standing::OnHold
    } else {
        Standing::Good
    }
}

/// What several revocations of one certificate come to: the earliest time, and the reason that does
/// the most harm. None is as harmful as any. A suspension is not among them, and nothing is left if
/// there is no more than that.
///
/// Responders often leave the reason out where the list of the same issuer has it. So a revocation
/// without one is passed over if another of the same time states it, be it that of a suspension. If
/// the other is of another time it is not: it can be another event.
pub(crate) fn worst_of(revocations: &[Revocation]) -> Option<Revocation> {
    let stated = revocations.iter().filter(|one| one.reason.is_some());
    let stated: BTreeSet<_> = stated.map(|one| one.time).collect();
    let is_explained = |one: &Revocation| one.reason.is_none() && stated.contains(&one.time);
    let for_good = revocations
        .iter()
        .filter(|one| !is_on_hold(one) && !is_explained(one));
    let harm = |reason: &Option<RevocationReason>| match reason {
        Some(reason) if reason.is_harmless() => 2,
        None => 1,
        Some(_) => 0,
    };
    let time = for_good.clone().map(|one| one.time).min()?;
    let reason = for_good.map(|one| one.reason).min_by_key(harm)?;
    Some(Revocation { time, reason })
}

fn is_on_hold(revocation: &Revocation) -> bool {
    revocation.reason == Some(RevocationReason::CertificateHold)
}

fn is_fresh(answer: &Answer, longest_age: Option<TimeDelta>, at: DateTime<Utc>) -> bool {
    let is_young = longest_age.map(|longest| at - answer.this_update <= longest);
    let is_current = answer.next_update.map(|next| at < next);
    is_young.or(is_current).unwrap_or(false) && is_current.unwrap_or(true)
}
