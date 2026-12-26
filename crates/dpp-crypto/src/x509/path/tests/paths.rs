//! Paths that are found.

use rcgen::{BasicConstraints, ExtendedKeyUsagePurpose, IsCa, date_time_ymd};

use super::searching::{search, search_in};
use crate::x509::test_support::{root, root_with};

#[test]
fn a_path_goes_from_the_certificate_to_the_anchor() {
    let top = root("Top", |_| {});
    let middle = top.issue("Middle", |_| {});
    let service = middle.service(|_| {});
    let path = search(&service, &[&middle], &[&top]).expect("a path");
    let expected = [service.certificate, middle.certificate, top.certificate];
    assert_eq!(path.certificates(), expected);
}

#[test]
fn an_anchor_may_stand_anywhere() {
    let top = root("Top", |_| {});
    let middle = top.issue("Middle", |_| {});
    let service = middle.service(|_| {});
    let short = search(&service, &[&middle, &top], &[&middle]).expect("a path");
    assert_eq!(short.certificates().len(), 2);
    let itself = search(&service, &[], &[&service]).expect("a path");
    assert_eq!(itself.certificates(), [service.certificate]);
}

/// One certificate of the middle has ended, and another for the same key has not.
#[test]
fn a_dead_end_does_not_stop_the_search() {
    let top = root("Top", |_| {});
    let old = top.issue("Middle", |params| {
        params.not_after = date_time_ymd(2028, 2, 1)
    });
    let new = top.certify("Middle", old.copy_of_key(), |_| {});
    let service = old.service(|_| {});
    for others in [[&old, &new], [&new, &old]] {
        let path = search(&service, &others, &[&top]).expect("a path");
        assert_eq!(path.certificates()[1], new.certificate);
    }
}

/// Whoever makes a token can put anything next to the certificates in it.
#[test]
fn what_is_not_a_certificate_does_not_spoil_the_rest() {
    let top = root("Top", |_| {});
    let middle = top.issue("Middle", |_| {});
    let service = middle.service(|_| {});
    let others = [b"nothing".to_vec(), Vec::new(), middle.certificate];
    assert!(search_in(&service, &[], &others, &[&top]).is_ok());
}

/// The first issuer the caller has leads to certificates that all issue each other, and the
/// second to the anchor. Whoever makes a token can fill it with the former.
#[test]
fn what_is_in_a_token_takes_no_try_from_the_caller() {
    let top = root("Top", |_| {});
    let ring = root("Ring", |_| {});
    let astray = ring.issue("Middle", |_| {});
    let middle = top.certify("Middle", astray.copy_of_key(), |_| {});
    let service = middle.service(|_| {});
    let more = [astray.certificate, middle.certificate.clone()];
    let in_token: Vec<_> = (0..12)
        .map(|_| root_with("Ring", ring.copy_of_key(), |_| {}).certificate)
        .collect();
    let path = search_in(&service, &more, &in_token, &[&top]).expect("a path");
    assert_eq!(path.certificates()[1], middle.certificate);
    // The token can hold all that is needed as well.
    assert!(search_in(&service, &[], &more, &[&top]).is_ok());
}

/// A caller who puts several trusted lists together can have one certificate many times. It is
/// tried once, and does not take the place of the next.
#[test]
fn an_anchor_that_is_named_often_is_one_anchor() {
    let top = root("Top", |_| {});
    let namesake = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut anchors = vec![&namesake; 100];
    anchors.push(&top);
    let path = search(&service, &[], &anchors).expect("a path");
    assert_eq!(path.certificates()[1], top.certificate);
}

#[test]
fn an_issuer_may_state_a_limit_that_fits() {
    let top = root("Top", |params| {
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(1));
    });
    // One for any purpose is for this one as well (RFC 5280 §4.2.1.12).
    for usage in [
        ExtendedKeyUsagePurpose::TimeStamping,
        ExtendedKeyUsagePurpose::Any,
    ] {
        let middle = top.issue("Middle", |params| {
            params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
            params.extended_key_usages = vec![usage.clone()];
        });
        let service = middle.service(|_| {});
        let found = search(&service, &[&middle], &[&top]);
        assert!(found.is_ok(), "{usage:?}: {found:?}");
    }
}
