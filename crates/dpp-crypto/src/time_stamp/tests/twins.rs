//! An issuer with two certificates for one key, of which one is not for lists.

use chrono::{DateTime, Utc};

use super::super::{
    CertificatePathError, Revocation, RevocationData, RevocationReason, TimeStampVerdict,
    Undetermined,
};
use super::world::{World, not_for_lists, undetermined};
use crate::x509::test_support::{
    Authority, ListDraft, ResponseDraft, june, revoked, root, root_with,
};

/// A list says that the key was stolen, and a response that all is well.
#[test]
fn the_order_of_the_paths_does_not_matter() {
    let (world, twin) = World::with_twin();
    let stolen = ListDraft::naming(&world.middle, revoked(&world.service, june(10), Some(1)));
    let good = [ResponseDraft::of(&world.service, &world.middle).write()];
    let of_top = ListDraft::of(&world.top).write();
    for verdict in world.judge_with_twin(&twin, &[of_top, stolen.write()], &good) {
        let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
        assert!(is_expected, "{verdict:?}");
    }
    // One path that holds is enough where the other one decides nothing.
    let of_twin = ListDraft::naming(&world.top, revoked(&twin, june(1), Some(4))).write();
    for verdict in world.judge_with_twin(&twin, &[of_twin], &good) {
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    }
}

/// The response says that the service was replaced, and the list that its key was stolen before.
/// Both are from before the token.
#[test]
fn of_two_revocations_the_worst_reason_counts() {
    let (world, twin) = World::with_twin();
    let date = |text: &str| text.parse::<DateTime<Utc>>().expect("a time");
    let stolen = Revocation {
        time: date("2028-01-15T00:00:00Z"),
        reason: Some(RevocationReason::KeyCompromise),
    };
    let entry = revoked(&world.service, stolen.time, Some(1));
    let mut replaced = ResponseDraft::of(&world.service, &world.middle);
    replaced.revoke(date("2028-02-01T00:00:00Z"), Some(4));
    let lists = [
        ListDraft::of(&world.top).write(),
        ListDraft::naming(&world.middle, entry).write(),
    ];
    for verdict in world.judge_with_twin(&twin, &lists, &[replaced.write()]) {
        assert_eq!(verdict, TimeStampVerdict::DoesNotHold(stolen));
    }
}

/// The response gives no reason, and the list has it for the same moment.
#[test]
fn a_reason_counts_under_each_certificate_of_an_issuer() {
    let (world, twin) = World::with_twin();
    let mut without = ResponseDraft::of(&world.service, &world.middle);
    without.revoke(june(1), None);
    let judge = |reason| {
        let entry = revoked(&world.service, june(1), Some(reason));
        let lists = [
            ListDraft::of(&world.top).write(),
            ListDraft::naming(&world.middle, entry).write(),
        ];
        world.judge_with_twin(&twin, &lists, &[without.write()])
    };
    for verdict in judge(4) {
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    }
    for verdict in judge(6) {
        assert_eq!(verdict, undetermined(Undetermined::OnHold));
    }
    for verdict in judge(1) {
        let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
        assert!(is_expected, "{verdict:?}");
    }
}

/// The response of 14 June says that the service is good.
#[test]
fn a_suspension_counts_under_each_certificate_of_an_issuer() {
    let (world, twin) = World::with_twin();
    let good = [ResponseDraft::of(&world.service, &world.middle).write()];
    let of_top = ListDraft::of(&world.top).write();
    let entry = revoked(&world.service, june(1), Some(6));
    let mut suspended = ListDraft::naming(&world.middle, entry);
    let lists = [of_top.clone(), suspended.write()];
    for verdict in world.judge_with_twin(&twin, &lists, &good) {
        assert_eq!(verdict, undetermined(Undetermined::OnHold));
    }
    suspended.this_update = june(10);
    let lists = [of_top, suspended.write()];
    for verdict in world.judge_with_twin(&twin, &lists, &good) {
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    }
}

/// One step further up. The top has the two certificates, and the key of the middle was stolen.
#[test]
fn an_issuer_is_revoked_under_each_certificate_of_its_own_issuer() {
    let above = root("Above", |_| {});
    let top = above.issue("Top", |_| {});
    let twin = above.certify("Top", top.copy_of_key(), not_for_lists);
    let middle = top.issue("Middle", |_| {});
    let service = middle.service(|_| {});
    let world = World {
        top,
        middle,
        service,
    };
    let stolen = ListDraft::naming(&world.top, revoked(&world.middle, june(1), Some(1)));
    let judge = |of_top: &ListDraft<'_>, tops: [&Authority; 2]| {
        let data = RevocationData {
            lists: &[
                &ListDraft::of(&above),
                of_top,
                &ListDraft::of(&world.middle),
            ]
            .map(ListDraft::write),
            responses: &[ResponseDraft::of(&world.middle, &world.top).write()],
            longest_age: None,
        };
        let [first, second] = tops;
        let more = [first, second, &world.middle].map(|issuer| issuer.certificate.clone());
        let anchors = [above.certificate.clone()];
        world.statement().judge(&more, &anchors, &data, june(15))
    };
    for tops in [[&world.top, &twin], [&twin, &world.top]] {
        let verdict = judge(&ListDraft::of(&world.top), tops);
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
        let verdict = judge(&stolen, tops);
        let is_expected = matches!(
            verdict,
            TimeStampVerdict::Undetermined(Undetermined::IssuerRevoked(_))
        );
        assert!(is_expected, "{verdict:?}");
    }
}

/// The certificate of the middle that is for lists was revoked. Under the other one no list can say
/// that the service is good.
#[test]
fn a_list_clears_nothing_for_an_issuer_that_is_not_for_lists() {
    let (world, twin) = World::with_twin();
    let entry = revoked(&world.middle, june(1), Some(1));
    let lists = [
        ListDraft::naming(&world.top, entry).write(),
        ListDraft::of(&world.middle).write(),
    ];
    for verdict in world.judge_with_twin(&twin, &lists, &[]) {
        let TimeStampVerdict::Undetermined(why) = verdict else {
            panic!("{verdict:?}");
        };
        let is_expected = matches!(
            why,
            Undetermined::IssuerRevoked(_) | Undetermined::NoRevocationData
        );
        assert!(is_expected, "{why:?}");
    }
}

/// Whoever stole the key makes the token, and chooses what is in it. The certificate that is for
/// lists can be left out, or come after more ways to go than are tried.
#[test]
fn what_is_in_a_token_cannot_hide_a_revocation() {
    let (world, twin) = World::with_twin();
    let of_top = ListDraft::of(&world.top).write();
    let stolen = ListDraft::naming(&world.middle, revoked(&world.service, june(10), Some(1)));
    let anchors = [world.top.certificate.clone()];
    let judge = |lists: &[Vec<u8>], in_token: Vec<Vec<u8>>| {
        let data = RevocationData {
            lists,
            responses: &[ResponseDraft::of(&world.service, &world.middle).write()],
            longest_age: None,
        };
        let mut statement = world.statement();
        statement.other_certificates = in_token;
        let more = [twin.certificate.clone()];
        statement.judge(&more, &anchors, &data, june(15))
    };
    let ring = (0..12).map(|_| root_with("Middle", world.middle.copy_of_key(), not_for_lists));
    let mut many: Vec<_> = ring.map(|one| one.certificate).collect();
    many.push(world.middle.certificate.clone());
    for in_token in [Vec::new(), vec![world.middle.certificate.clone()], many] {
        let verdict = judge(&[of_top.clone(), stolen.write()], in_token.clone());
        let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
        assert!(is_expected, "{verdict:?}");
        let verdict = judge(std::slice::from_ref(&of_top), in_token);
        assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    }
}

/// Both certificates are for lists, and one has the key in its compressed form. A response names the
/// issuer by a hash of the key as it is written, so it would count under one of them only.
#[test]
fn a_key_has_one_form() {
    let world = World::new();
    let compressed = world
        .top
        .certify_compressed("Middle", world.middle.copy_of_key());
    let mut stolen = ResponseDraft::of(&world.service, &world.middle);
    stolen.revoke(june(1), Some(1));
    let lists = [&world.top, &world.middle].map(|issuer| ListDraft::of(issuer).write());
    let data = RevocationData {
        lists: &lists,
        responses: &[stolen.write()],
        longest_age: None,
    };
    let anchors = [world.top.certificate.clone()];
    let judge = |issuers: &[&Authority]| {
        let more: Vec<_> = issuers.iter().map(|one| one.certificate.clone()).collect();
        world.statement().judge(&more, &anchors, &data, june(15))
    };
    for issuers in [[&world.middle, &compressed], [&compressed, &world.middle]] {
        let verdict = judge(&issuers);
        let is_expected = matches!(verdict, TimeStampVerdict::DoesNotHold(_));
        assert!(is_expected, "{verdict:?}");
    }
    let verdict = judge(&[&compressed]);
    let TimeStampVerdict::Undetermined(Undetermined::NoPath(why)) = verdict else {
        panic!("{verdict:?}");
    };
    assert!(
        matches!(why, CertificatePathError::Unsupported(_)),
        "{why:?}"
    );
}
