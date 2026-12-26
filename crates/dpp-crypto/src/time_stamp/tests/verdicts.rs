//! What becomes of a token with trust anchors and revocation data.

use chrono::{DateTime, Utc};
use rcgen::{CertificateParams, KeyUsagePurpose};

use super::super::{
    CertificatePathError, Revocation, RevocationData, RevocationReason, TimeStampStatement,
    TimeStampVerdict, Undetermined, read_time_stamp_token,
};
use super::service::Draft;
use crate::x509::test_support::{
    Authority, ListDraft, ResponseDraft, june, revoked, root, root_with,
};

const STAMPED: &[u8] = b"the signature value of a JWS";

/// Top, middle and service.
struct World {
    top: Authority,
    middle: Authority,
    service: Authority,
}

impl World {
    fn new() -> Self {
        let top = root("Top", |_| {});
        let middle = top.issue("Middle", |_| {});
        let service = middle.service(|_| {});
        Self {
            top,
            middle,
            service,
        }
    }

    /// With another certificate for the key of the middle, which is not for lists.
    fn with_twin() -> (Self, Authority) {
        let world = Self::new();
        let key = world.middle.copy_of_key();
        let twin = world.top.certify("Middle", key, |params| {
            not_for_lists(params);
            params.serial_number = Some(7_u64.into());
        });
        (world, twin)
    }

    /// Of 14 March 2028.
    fn statement(&self) -> TimeStampStatement {
        let service = &self.service;
        let token = Draft::good().token_of(&service.certificate, &service.key, STAMPED);
        read_time_stamp_token(&token, STAMPED).expect("a time-stamp")
    }

    /// With the top as the anchor.
    fn judge(&self, lists: &[&ListDraft<'_>], at: DateTime<Utc>) -> TimeStampVerdict {
        let lists: Vec<_> = lists.iter().map(|list| list.write()).collect();
        let data = RevocationData {
            lists: &lists,
            ..RevocationData::default()
        };
        let more = [self.middle.certificate.clone()];
        let anchors = [self.top.certificate.clone()];
        self.statement().judge(&more, &anchors, &data, at)
    }
}

fn not_for_lists(params: &mut CertificateParams) {
    params.key_usages = vec![KeyUsagePurpose::KeyCertSign];
}

fn undetermined(why: Undetermined) -> TimeStampVerdict {
    TimeStampVerdict::Undetermined(why)
}

#[test]
fn a_token_holds_with_a_path_and_data_for_all_of_it() {
    let world = World::new();
    let (of_top, of_middle) = (ListDraft::of(&world.top), ListDraft::of(&world.middle));
    let verdict = world.judge(&[&of_top, &of_middle], june(15));
    let TimeStampVerdict::Holds(path) = verdict else {
        panic!("{verdict:?}");
    };
    assert_eq!(path.certificates().len(), 3);

    let missing = undetermined(Undetermined::NoRevocationData);
    assert_eq!(world.judge(&[&of_top], june(15)), missing);
    assert_eq!(world.judge(&[&of_middle], june(15)), missing);
    let old = undetermined(Undetermined::RevocationDataTooOld);
    assert_eq!(world.judge(&[&of_top, &of_middle], june(22)), old);
}

/// The lists are of 14 June, and a token of March can be judged as of the 13th.
#[test]
fn data_from_later_decides_nothing() {
    let world = World::new();
    let (of_top, of_middle) = (ListDraft::of(&world.top), ListDraft::of(&world.middle));
    let verdict = world.judge(&[&of_top, &of_middle], june(13));
    assert_eq!(verdict, undetermined(Undetermined::RevocationDataTooNew));
}

#[test]
fn lists_and_responses_count_together() {
    let world = World::new();
    let data = RevocationData {
        lists: &[ListDraft::of(&world.top).write()],
        responses: &[ResponseDraft::of(&world.service, &world.middle).write()],
        longest_age: None,
    };
    let more = [world.middle.certificate.clone()];
    let anchors = [world.top.certificate.clone()];
    let verdict = world.statement().judge(&more, &anchors, &data, june(15));
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
}

/// RFC 3161 §4. The token is of 14 March.
#[test]
fn an_older_token_outlives_a_harmless_revocation() {
    let world = World::new();
    let of_top = ListDraft::of(&world.top);
    let february = "2028-02-01T00:00:00Z".parse().expect("a time");
    let to_the_second = "2028-03-14T10:00:00Z".parse().expect("a time");
    for reason in [
        None,
        Some(0),
        Some(1),
        Some(2),
        Some(3),
        Some(4),
        Some(5),
        Some(9),
        Some(10),
    ] {
        let is_harmless = matches!(reason, Some(0 | 3 | 4 | 5));
        for (time, is_after) in [(june(1), true), (february, false), (to_the_second, false)] {
            let entry = revoked(&world.service, time, reason);
            let of_middle = ListDraft::naming(&world.middle, entry);
            let verdict = world.judge(&[&of_top, &of_middle], june(15));
            let what = format!("{reason:?} at {time}: {verdict:?}");
            if is_harmless && is_after {
                assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{what}");
            } else {
                assert!(
                    matches!(verdict, TimeStampVerdict::DoesNotHold(_)),
                    "{what}"
                );
            }
        }
    }
}

#[test]
fn a_certificate_on_hold_decides_nothing() {
    let world = World::new();
    let of_top = ListDraft::of(&world.top);
    let of_middle = ListDraft::naming(&world.middle, revoked(&world.service, june(1), Some(6)));
    let verdict = world.judge(&[&of_top, &of_middle], june(15));
    assert_eq!(verdict, undetermined(Undetermined::OnHold));
}

#[test]
fn a_revoked_issuer_decides_nothing() {
    let world = World::new();
    let of_middle = ListDraft::of(&world.middle);
    let of_top = ListDraft::naming(&world.top, revoked(&world.middle, june(1), Some(4)));
    let verdict = world.judge(&[&of_top, &of_middle], june(15));
    let is_expected = matches!(
        verdict,
        TimeStampVerdict::Undetermined(Undetermined::IssuerRevoked(_))
    );
    assert!(is_expected, "{verdict:?}");
}

/// Two certificates for the key of one issuer, and one of them is not for lists. The list with the
/// stolen key counts under the other one, and the older response says that all is well.
#[test]
fn the_order_of_the_paths_does_not_matter() {
    let (world, twin) = World::with_twin();
    let stolen = ListDraft::naming(&world.middle, revoked(&world.service, june(10), Some(1)));
    let judge = |issuers: [&Authority; 2], lists: &[Vec<u8>]| {
        let data = RevocationData {
            lists,
            responses: &[ResponseDraft::of(&world.service, &world.middle).write()],
            longest_age: None,
        };
        let more = issuers.map(|issuer| issuer.certificate.clone());
        let anchors = [world.top.certificate.clone()];
        world.statement().judge(&more, &anchors, &data, june(15))
    };
    let of_top = ListDraft::of(&world.top).write();
    let of_twin = ListDraft::naming(&world.top, revoked(&twin, june(1), Some(4))).write();
    for issuers in [[&world.middle, &twin], [&twin, &world.middle]] {
        let verdict = judge(issuers, &[of_top.clone(), stolen.write()]);
        let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
        assert!(is_expected, "{verdict:?}");
        // One path that holds is enough where the other one decides nothing.
        let verdict = judge(issuers, std::slice::from_ref(&of_twin));
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    }
}

/// The response says that the service was replaced, and one of the two issuers has a list as well,
/// which says that the key was stolen before. Both are from before the token.
#[test]
fn of_two_paths_that_refuse_a_token_the_worst_reason_counts() {
    let (world, twin) = World::with_twin();
    let date = |text: &str| text.parse::<DateTime<Utc>>().expect("a time");
    let stolen = Revocation {
        time: date("2028-01-15T00:00:00Z"),
        reason: Some(RevocationReason::KeyCompromise),
    };
    let entry = revoked(&world.service, stolen.time, Some(1));
    let mut replaced = ResponseDraft::of(&world.service, &world.middle);
    replaced.revoke(date("2028-02-01T00:00:00Z"), Some(4));
    let data = RevocationData {
        lists: &[
            ListDraft::of(&world.top).write(),
            ListDraft::naming(&world.middle, entry).write(),
        ],
        responses: &[replaced.write()],
        longest_age: None,
    };
    let anchors = [world.top.certificate.clone()];
    for issuers in [[&world.middle, &twin], [&twin, &world.middle]] {
        let more = issuers.map(|issuer| issuer.certificate.clone());
        let verdict = world.statement().judge(&more, &anchors, &data, june(15));
        assert_eq!(verdict, TimeStampVerdict::DoesNotHold(stolen));
    }
}

/// The caller trusts the middle. Whoever made the token can fill it with certificates that could
/// have issued that one, and they decide nothing.
#[test]
fn what_is_above_an_anchor_is_not_looked_at() {
    let world = World::new();
    let mut statement = world.statement();
    let namesakes = (0..101).map(|number| {
        let mut namesake = world.top.certificate.clone();
        *namesake.last_mut().expect("a signature") = number;
        namesake
    });
    statement.other_certificates = namesakes.collect();
    let data = RevocationData {
        lists: &[ListDraft::of(&world.middle).write()],
        ..RevocationData::default()
    };
    let anchors = [world.middle.certificate.clone()];
    let verdict = statement.judge(&[], &anchors, &data, june(15));
    let TimeStampVerdict::Holds(path) = verdict else {
        panic!("{verdict:?}");
    };
    assert_eq!(path.certificates().len(), 2);
}

/// Whoever stole the key makes the token, and chooses what is in it. The certificate that shows the
/// theft comes last, after more ways to go than are tried.
#[test]
fn a_path_that_holds_is_not_enough_where_not_all_were_seen() {
    let (world, twin) = World::with_twin();
    let stolen = ListDraft::naming(&world.middle, revoked(&world.service, june(10), Some(1)));
    let data = RevocationData {
        lists: &[ListDraft::of(&world.top).write(), stolen.write()],
        responses: &[ResponseDraft::of(&world.service, &world.middle).write()],
        longest_age: None,
    };
    let anchors = [world.top.certificate.clone()];
    let judge = |in_token: Vec<Vec<u8>>| {
        let mut statement = world.statement();
        statement.other_certificates = in_token;
        let more = [twin.certificate.clone()];
        statement.judge(&more, &anchors, &data, june(15))
    };
    let verdict = judge(Vec::new());
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    let verdict = judge(vec![world.middle.certificate.clone()]);
    let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
    assert!(is_expected, "{verdict:?}");

    let ring = (0..12).map(|_| root_with("Middle", world.middle.copy_of_key(), not_for_lists));
    let mut in_token: Vec<_> = ring.map(|one| one.certificate).collect();
    in_token.push(world.middle.certificate.clone());
    assert_eq!(judge(in_token), undetermined(Undetermined::TooManyPaths));
}

/// The same service was revoked twice, and the first time without a reason.
#[test]
fn a_later_reason_does_not_excuse_an_earlier_revocation() {
    let world = World::new();
    let of_top = ListDraft::of(&world.top);
    let judge = |later| {
        let without = revoked(&world.service, june(3), None);
        let of_middle = ListDraft::naming(&world.middle, without);
        let entry = revoked(&world.service, june(later), Some(4));
        let replaced = ListDraft::naming(&world.middle, entry);
        world.judge(&[&of_top, &of_middle, &replaced], june(15))
    };
    let verdict = judge(9);
    let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
    assert!(is_expected, "{verdict:?}");
    let verdict = judge(3);
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
}

/// A token is judged as soon as it is there, by a clock that is a little behind.
#[test]
fn the_clock_of_a_service_may_be_ahead() {
    let world = World::new();
    let anchors = [world.service.certificate.clone()];
    let judge = |at: &str| {
        let none = RevocationData::default();
        let at = at.parse().expect("a time");
        world.statement().judge(&[], &anchors, &none, at)
    };
    let verdict = judge("2028-03-14T09:55:00Z");
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    let verdict = judge("2028-03-14T09:54:59Z");
    assert_eq!(verdict, undetermined(Undetermined::InTheFuture));
}

#[test]
fn a_service_that_is_trusted_itself_needs_no_data() {
    let world = World::new();
    let anchors = [world.service.certificate.clone()];
    let judge = |at| {
        let none = RevocationData::default();
        world.statement().judge(&[], &anchors, &none, at)
    };
    assert!(matches!(judge(june(15)), TimeStampVerdict::Holds(_)));
    // The token is of March.
    let january = "2028-01-15T00:00:00Z".parse().expect("a time");
    assert_eq!(judge(january), undetermined(Undetermined::InTheFuture));
}

#[test]
fn without_an_anchor_nothing_is_decided() {
    let world = World::new();
    let more = [
        world.middle.certificate.clone(),
        world.top.certificate.clone(),
    ];
    let verdict = world
        .statement()
        .judge(&more, &[], &RevocationData::default(), june(15));
    let why = Undetermined::NoPath(CertificatePathError::NoIssuer);
    assert_eq!(verdict, undetermined(why));
}

/// Two authorities certified the same key, and there is data about one of the certificates.
#[test]
fn a_second_path_is_tried_where_the_first_lacks_data() {
    let world = World::new();
    let other_top = root("Other top", |_| {});
    let other = other_top.certify("Middle", world.middle.copy_of_key(), |_| {});
    let more = [world.middle.certificate.clone(), other.certificate];
    let mut anchors = [world.top.certificate.clone(), other_top.certificate.clone()];
    let of_middle = ListDraft::of(&world.middle).write();
    for issuer in [&world.top, &other_top] {
        let data = RevocationData {
            lists: &[ListDraft::of(issuer).write(), of_middle.clone()],
            ..RevocationData::default()
        };
        for _ in 0..2 {
            anchors.reverse();
            let verdict = world.statement().judge(&more, &anchors, &data, june(15));
            let TimeStampVerdict::Holds(path) = verdict else {
                panic!("{verdict:?}");
            };
            assert_eq!(path.certificates()[2], issuer.certificate);
        }
    }
}
