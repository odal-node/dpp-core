//! Revocation lists.

use chrono::TimeDelta;
use rcgen::{CrlDistributionPoint, CustomExtension, KeyUsagePurpose};

use super::super::{Revocation, RevocationData, RevocationReason, Standing};
use super::asking::{by_list, standing_at};
use crate::x509::test_support::{
    EXAMPLE, ListDraft, SEQUENCE, critical, der, extension, june, revoked, root,
};

const SCOPE: &str = "2.5.29.28";

#[test]
fn a_certificate_that_is_not_named_is_good() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let other = top.service(|_| {});
    assert_eq!(
        by_list(&service, &top, ListDraft::of(&top).write()),
        Standing::Good
    );
    let list = ListDraft::naming(&top, revoked(&other, june(10), Some(1)));
    assert_eq!(by_list(&service, &top, list.write()), Standing::Good);
}

#[test]
fn a_revocation_is_read_with_its_reason() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let standing = |reason| {
        let list = ListDraft::naming(&top, revoked(&service, june(10), reason));
        by_list(&service, &top, list.write())
    };
    let revoked = |reason| {
        Standing::Revoked(Revocation {
            time: june(10),
            reason,
        })
    };
    assert_eq!(standing(None), revoked(None));
    assert_eq!(
        standing(Some(1)),
        revoked(Some(RevocationReason::KeyCompromise))
    );
    assert_eq!(
        standing(Some(4)),
        revoked(Some(RevocationReason::Superseded))
    );
    assert_eq!(standing(Some(6)), Standing::OnHold);
    // 7 is not a reason, and a list that cannot be read says nothing.
    assert_eq!(standing(Some(7)), Standing::NoData);
}

/// RFC 5280 §5. Version 1 has no extensions, so its entries have no reasons.
#[test]
fn a_list_of_version_1_counts_as_well() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let standing = |version, entry: Option<Vec<u8>>, extensions: Vec<Vec<u8>>| {
        let mut list = ListDraft::of(&top);
        list.version = version;
        list.entries.extend(entry);
        list.extensions = extensions;
        by_list(&service, &top, list.write())
    };
    let named = |reason| Some(revoked(&service, june(10), reason));
    assert_eq!(standing(None, None, vec![]), Standing::Good);
    let standing_if_named = standing(None, named(None), vec![]);
    let expected = Revocation {
        time: june(10),
        reason: None,
    };
    assert_eq!(standing_if_named, Standing::Revoked(expected));

    let number = extension("2.5.29.20", &[2, 1, 1]);
    assert_eq!(
        standing(Some(1), None, vec![number.clone()]),
        Standing::Good
    );
    for refused in [
        standing(None, None, vec![number]),
        standing(None, named(Some(1)), vec![]),
        standing(Some(2), None, vec![]),
    ] {
        assert_eq!(refused, Standing::NoData);
    }
}

/// RFC 5280 §5.3.1: `removeFromCRL` is for lists of changes.
#[test]
fn a_whole_list_takes_nothing_back() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let other = top.service(|_| {});
    let list = |certificate| ListDraft::naming(&top, revoked(certificate, june(10), Some(8)));
    let standing = by_list(&service, &top, list(&service).write());
    assert_eq!(standing, Standing::NoData);
    let standing = by_list(&service, &top, list(&other).write());
    assert_eq!(standing, Standing::Good);
}

/// A list that is not enough to say that all is well still says who was revoked.
#[test]
fn a_revocation_counts_from_a_list_that_is_not_complete() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let other = top.service(|_| {});
    let point = der(0x86, &[b"http://example.com/2.crl"]);
    let point = der(0xa0, &[&der(0xa0, &[&point])]);
    let some_reasons: &[u8] = &[0x83, 2, 6, 0x40];
    for extension in [
        critical("2.5.29.27", &[2, 1, 1]),
        critical(SCOPE, &der(SEQUENCE, &[some_reasons])),
        critical(SCOPE, &der(SEQUENCE, &[&point])),
    ] {
        let standing = |certificate, reason| {
            let mut list = ListDraft::naming(&top, revoked(certificate, june(10), Some(reason)));
            list.extensions = vec![extension.clone()];
            by_list(&service, &top, list.write())
        };
        let expected = Revocation {
            time: june(10),
            reason: Some(RevocationReason::KeyCompromise),
        };
        assert_eq!(standing(&service, 1), Standing::Revoked(expected));
        assert_eq!(standing(&other, 1), Standing::NoData);
        // `removeFromCRL`, which says nothing of what came after.
        assert_eq!(standing(&service, 8), Standing::NoData);
    }
}

/// An issuer goes on with the same key and a new certificate, and its lists go on as well.
#[test]
fn a_list_from_after_the_issuer_ended_says_nothing_good() {
    let top = root("Top", |params| {
        params.not_after = rcgen::date_time_ymd(2028, 6, 14);
    });
    let service = top.service(|_| {});
    let standing = |entry: Option<Vec<u8>>| {
        let mut list = ListDraft::of(&top);
        list.entries.extend(entry);
        by_list(&service, &top, list.write())
    };
    assert_eq!(standing(None), Standing::NoData);
    let standing = standing(Some(revoked(&service, june(10), Some(1))));
    assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
}

#[test]
fn a_certificate_can_be_named_twice() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let for_good = revoked(&service, june(10), Some(1));
    let on_hold = revoked(&service, june(9), Some(6));
    for entries in [[&for_good, &on_hold], [&on_hold, &for_good]] {
        let mut list = ListDraft::of(&top);
        list.entries = entries.into_iter().cloned().collect();
        let standing = by_list(&service, &top, list.write());
        assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
    }
}

#[test]
fn only_the_issuer_can_say_it() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    for other in [root("Top", |_| {}), root("Another", |_| {})] {
        let list = ListDraft::of(&other).write();
        assert_eq!(by_list(&service, &top, list), Standing::NoData);
    }
    for usages in [vec![KeyUsagePurpose::KeyCertSign], Vec::new()] {
        let limited = root("Top", |params| params.key_usages = usages);
        let service = limited.service(|_| {});
        let list = ListDraft::of(&limited).write();
        assert_eq!(by_list(&service, &limited, list), Standing::NoData);
        // The key is not for lists, and it is still the one of the issuer.
        let entry = revoked(&service, june(10), Some(1));
        let list = ListDraft::naming(&limited, entry).write();
        let standing = by_list(&service, &limited, list);
        assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
    }
}

/// A bit that nobody signed can be changed. No bit changes what the list says.
#[test]
fn a_changed_bit_gives_no_other_answer() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let list = ListDraft::naming(&top, revoked(&service, june(10), Some(1))).write();
    let good = by_list(&service, &top, list.clone());
    for place in 0..list.len() {
        let mut changed = list.clone();
        changed[place] ^= 1 << (place % 8);
        let standing = by_list(&service, &top, changed);
        assert!(
            standing == good || standing == Standing::NoData,
            "byte {place}"
        );
    }
}

/// Issuers split their lists, and one part says nothing about the certificates of another.
#[test]
fn a_list_for_other_certificates_is_no_answer() {
    let point = |uri: &str| {
        let uri = der(0x86, &[uri.as_bytes()]);
        der(0xa0, &[&der(0xa0, &[&uri])])
    };
    let points_to = |uri: &str| CrlDistributionPoint {
        uris: vec![uri.to_owned()],
    };
    let top = root("Top", |_| {});
    let service = top.service(|params| {
        params.crl_distribution_points = vec![points_to("http://example.com/1.crl")];
    });
    let middle = top.issue("Middle", |_| {});
    let for_services: &[u8] = &[0x81, 1, 0xff];
    let for_issuers: &[u8] = &[0x82, 1, 0xff];
    let some_reasons: &[u8] = &[0x83, 2, 6, 0x40];
    let by_others: &[u8] = &[0x84, 1, 0xff];
    let cases = [
        (&service, for_services, Standing::Good),
        (&middle, for_services, Standing::NoData),
        (&service, for_issuers, Standing::NoData),
        (&middle, for_issuers, Standing::Good),
        (&service, some_reasons, Standing::NoData),
        (&service, by_others, Standing::NoData),
        (&service, &point("http://example.com/1.crl"), Standing::Good),
        (
            &service,
            &point("http://example.com/2.crl"),
            Standing::NoData,
        ),
        (
            &middle,
            &point("http://example.com/1.crl"),
            Standing::NoData,
        ),
    ];
    for (certificate, scope, expected) in cases {
        let mut list = ListDraft::of(&top);
        list.extensions = vec![critical(SCOPE, &der(SEQUENCE, &[scope]))];
        assert_eq!(
            by_list(certificate, &top, list.write()),
            expected,
            "{scope:?}"
        );
    }
}

/// RFC 5280 §6.3.3, d3. The certificate says it, and the list does not have to repeat it.
#[test]
fn a_certificate_can_say_that_a_list_is_for_some_reasons() {
    let name = |uri: &str| {
        let uri = der(0x86, &[uri.as_bytes()]);
        der(0xa0, &[&der(0xa0, &[&uri])])
    };
    let (one, two) = (
        name("http://example.com/1.crl"),
        name("http://example.com/2.crl"),
    );
    let for_stolen_keys: &[u8] = &[0x81, 2, 6, 0x40];
    let of_one = der(SEQUENCE, &[&one, for_stolen_keys]);
    let of_two = der(SEQUENCE, &[&two]);
    let top = root("Top", |_| {});
    let service = |points: &[&[u8]]| {
        top.service(|params| {
            let points = der(SEQUENCE, points);
            let points = CustomExtension::from_oid_content(&[2, 5, 29, 31], points);
            params.custom_extensions.push(points);
        })
    };
    let (partly, wholly) = (service(&[&of_one]), service(&[&of_one, &of_two]));
    let no_points: &[u8] = &[0x30, 3, 1, 1, 0xff];
    let unreadable = service(&[no_points]);
    for (certificate, list_name, expected) in [
        (&partly, Some(&one), Standing::NoData),
        (&partly, None, Standing::NoData),
        (&wholly, Some(&one), Standing::NoData),
        (&wholly, Some(&two), Standing::Good),
        (&wholly, None, Standing::Good),
        (&unreadable, None, Standing::NoData),
    ] {
        let mut list = ListDraft::of(&top);
        let scope = list_name.map(|name| critical(SCOPE, &der(SEQUENCE, &[name])));
        list.extensions.extend(scope);
        let standing = by_list(certificate, &top, list.write());
        assert_eq!(standing, expected, "{list_name:?}");
        // Whom it names was revoked all the same.
        list.entries = vec![revoked(certificate, june(10), Some(1))];
        let standing = by_list(certificate, &top, list.write());
        assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
    }
}

#[test]
fn a_list_that_is_not_understood_is_no_answer() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    // A list of changes, which counts together with a whole one only.
    let delta = critical("2.5.29.27", &[2, 1, 1]);
    for (extension, expected) in [
        (extension(EXAMPLE, b"?"), Standing::Good),
        (critical(EXAMPLE, b"?"), Standing::NoData),
        (delta, Standing::NoData),
    ] {
        let mut list = ListDraft::of(&top);
        list.extensions = vec![extension];
        assert_eq!(by_list(&service, &top, list.write()), expected);
    }
}

#[test]
fn a_list_counts_until_the_next_one() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut list = ListDraft::of(&top);
    let with_next = [list.write()];
    list.next_update = None;
    let without_next = [list.write()];
    let days = TimeDelta::days;
    let cases = [
        (&with_next, None, 20, Standing::Good),
        (&with_next, None, 21, Standing::TooOld),
        (&with_next, Some(days(3)), 17, Standing::Good),
        (&with_next, Some(days(3)), 18, Standing::TooOld),
        (&with_next, Some(days(30)), 21, Standing::TooOld),
        (&without_next, None, 15, Standing::TooOld),
        (&without_next, Some(days(3)), 17, Standing::Good),
        (&without_next, Some(days(3)), 18, Standing::TooOld),
    ];
    for (lists, longest_age, day, expected) in cases {
        let data = RevocationData {
            lists,
            longest_age,
            ..RevocationData::default()
        };
        let standing = standing_at(&service, &top, &data, june(day));
        assert_eq!(standing, expected, "{longest_age:?} on day {day}");
    }
}

#[test]
fn the_newest_list_counts_and_a_revocation_stays() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let list = |day, entry: Option<Vec<u8>>| {
        let mut list = ListDraft::of(&top);
        list.this_update = june(day);
        list.entries.extend(entry);
        list.write()
    };
    let standing = |lists: &[Vec<u8>], day| {
        let data = RevocationData {
            lists,
            ..RevocationData::default()
        };
        standing_at(&service, &top, &data, june(day))
    };
    let on_hold = || Some(revoked(&service, june(1), Some(6)));
    let for_good = || Some(revoked(&service, june(1), Some(4)));
    assert_eq!(
        standing(&[list(12, on_hold()), list(13, None)], 15),
        Standing::Good
    );
    assert_eq!(
        standing(&[list(13, on_hold()), list(12, None)], 15),
        Standing::OnHold
    );
    // Long after both lists have ended.
    let stays = standing(&[list(12, for_good()), list(13, None)], 30);
    assert!(matches!(stays, Standing::Revoked(_)), "{stays:?}");
}
