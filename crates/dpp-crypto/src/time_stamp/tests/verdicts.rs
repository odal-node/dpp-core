//! What becomes of a token with trust anchors and revocation data.

use super::super::{CertificatePathError, RevocationData, TimeStampVerdict, Undetermined};
use super::world::{World, undetermined};
use crate::x509::test_support::{ListDraft, ResponseDraft, june, revoked, root};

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

/// Next to the service, the caller trusts the top. A list of the middle does not count against what
/// the caller says of the service.
#[test]
fn a_service_that_is_trusted_itself_is_not_looked_up() {
    let world = World::new();
    let stolen = ListDraft::naming(&world.middle, revoked(&world.service, june(1), Some(1)));
    let data = RevocationData {
        lists: &[ListDraft::of(&world.top).write(), stolen.write()],
        ..RevocationData::default()
    };
    let more = [world.middle.certificate.clone()];
    let [top, service] = [&world.top, &world.service].map(|one| one.certificate.clone());
    let judge = |anchors: &[Vec<u8>]| world.statement().judge(&more, anchors, &data, june(15));
    let verdict = judge(std::slice::from_ref(&top));
    let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
    assert!(is_expected, "{verdict:?}");
    let verdict = judge(&[top, service]);
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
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
