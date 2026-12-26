//! Several lists and responses about one certificate, with the time each is from.

use chrono::{DateTime, TimeDelta, Utc};

use super::super::{Revocation, RevocationData, RevocationReason, Standing};
use super::asking::standing_at;
use crate::x509::test_support::{Authority, ListDraft, ResponseDraft, june, revoked, root};

/// Top and service.
struct World(Authority, Authority);

impl World {
    fn new() -> Self {
        let top = root("Top", |_| {});
        let service = top.service(|_| {});
        Self(top, service)
    }

    /// A list that counts until the 21st, with a reason if it names the service.
    fn list(&self, from: DateTime<Utc>, reason: Option<u8>) -> Vec<u8> {
        let mut list = ListDraft::of(&self.0);
        list.this_update = from;
        let entry = reason.map(|reason| revoked(&self.1, june(1), Some(reason)));
        list.entries.extend(entry);
        list.write()
    }

    /// A response that does not say how long it counts.
    fn response(&self, from: DateTime<Utc>, reason: Option<u8>) -> Vec<u8> {
        let mut response = ResponseDraft::of(&self.1, &self.0);
        response.this_update = from;
        response.next_update = None;
        if reason.is_some() {
            response.revoke(june(1), reason);
        }
        response.write()
    }

    /// On 15 June.
    fn standing(&self, lists: &[Vec<u8>], responses: &[Vec<u8>]) -> Standing {
        let data = RevocationData {
            lists,
            responses,
            longest_age: None,
        };
        standing_at(&self.1, &self.0, &data, june(15))
    }
}

const ON_HOLD: Option<u8> = Some(6);
const STOLEN: Option<u8> = Some(1);

/// Services answer without a `nextUpdate`, and publish a list that has one.
#[test]
fn data_that_does_not_count_hides_none_that_does() {
    let world = World::new();
    let list = [world.list(june(12), None)];
    let newer = [world.response(june(14), None)];
    assert_eq!(world.standing(&[], &newer), Standing::TooOld);
    assert_eq!(world.standing(&list, &newer), Standing::Good);
}

/// It cannot say that all is well, and it is still the latest that was heard.
#[test]
fn a_suspension_in_data_that_does_not_count_is_heard() {
    let world = World::new();
    let list = [world.list(june(12), None)];
    let newer = [world.response(june(14), ON_HOLD)];
    let older = [world.response(june(11), ON_HOLD)];
    assert_eq!(world.standing(&list, &newer), Standing::OnHold);
    assert_eq!(world.standing(&list, &older), Standing::Good);
    assert_eq!(world.standing(&[], &newer), Standing::TooOld);
}

/// RFC 6960 §4.2.2.1. Clocks may differ by five minutes.
#[test]
fn data_from_later_says_nothing_good() {
    let world = World::new();
    let minutes = |count| june(15) + TimeDelta::minutes(count);
    let good = |count| world.list(minutes(count), None);
    assert_eq!(world.standing(&[good(5)], &[]), Standing::Good);
    assert_eq!(world.standing(&[good(6)], &[]), Standing::TooNew);
    // Neither of the two counts, and one is not from later.
    let old = world.response(june(14), None);
    assert_eq!(world.standing(&[good(6)], &[old]), Standing::TooOld);

    let suspended = world.list(june(14), ON_HOLD);
    let lifted_later = [suspended, good(6)];
    assert_eq!(world.standing(&lifted_later, &[]), Standing::OnHold);
    let now = world.list(june(14), None);
    let suspended_later = [now.clone(), world.list(minutes(6), ON_HOLD)];
    assert_eq!(world.standing(&suspended_later, &[]), Standing::OnHold);
    let revoked_later = [now, world.list(minutes(6), STOLEN)];
    let standing = world.standing(&revoked_later, &[]);
    assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
}

/// A list says that the certificate is suspended since 1 June, and a response that it was revoked
/// then, without the reason. It is one event, and it can still be taken back.
#[test]
fn a_response_without_a_reason_does_not_end_a_suspension() {
    let world = World::new();
    let response = |from, since| {
        let mut response = ResponseDraft::of(&world.1, &world.0);
        response.this_update = from;
        response.revoke(since, None);
        response.write()
    };
    let suspended = world.list(june(12), ON_HOLD);
    let list = std::slice::from_ref(&suspended);
    let same = [response(june(14), june(1))];
    assert_eq!(world.standing(list, &same), Standing::OnHold);
    // It is as new as the response is, and over when something newer says so.
    let lifted = [suspended.clone(), world.list(june(13), None)];
    assert_eq!(world.standing(&lifted, &same), Standing::OnHold);
    let older = [response(june(11), june(1))];
    assert_eq!(world.standing(&lifted, &older), Standing::Good);
    // Another event is not explained by it, and neither is one that states its own reason.
    let (another, stolen) = (
        [response(june(14), june(3))],
        [suspended.clone(), world.list(june(12), STOLEN)],
    );
    for (lists, responses, day, reason) in [
        (list, &another, 3, None),
        (&stolen, &same, 1, Some(RevocationReason::KeyCompromise)),
    ] {
        let time = june(day);
        let expected = Standing::Revoked(Revocation { time, reason });
        assert_eq!(world.standing(lists, responses), expected);
    }
}

/// Whoever has the key of a service has it, whatever else is said about the service. The earliest
/// time counts, and a reason that is stated is for revocations of the same time only.
#[test]
fn of_several_revocations_the_worst_counts() {
    use RevocationReason::{KeyCompromise, Superseded};
    let world = World::new();
    let list = |day, reason| {
        let entry = revoked(&world.1, june(day), reason);
        ListDraft::naming(&world.0, entry).write()
    };
    let response = |day, reason| {
        let mut response = ResponseDraft::of(&world.1, &world.0);
        response.revoke(june(day), reason);
        response.write()
    };
    const REPLACED: Option<u8> = Some(4);
    for (in_list, in_response, at_one_time, at_two_times) in [
        (STOLEN, REPLACED, Some(KeyCompromise), Some(KeyCompromise)),
        (STOLEN, None, Some(KeyCompromise), Some(KeyCompromise)),
        (REPLACED, REPLACED, Some(Superseded), Some(Superseded)),
        // A revocation of 3 June without a reason is not explained by one of the 9th.
        (REPLACED, None, Some(Superseded), None),
        (None, None, None, None),
    ] {
        for (one, other) in [(in_list, in_response), (in_response, in_list)] {
            for (first, second, reason) in [
                (3, 3, at_one_time),
                (3, 9, at_two_times),
                (9, 3, at_two_times),
            ] {
                let (lists, responses) = ([list(first, one)], [response(second, other)]);
                let time = june(3);
                let expected = Standing::Revoked(Revocation { time, reason });
                let what = format!("{one:?} on {first}, {other:?} on {second}");
                assert_eq!(world.standing(&lists, &responses), expected, "{what}");
            }
        }
    }
}
