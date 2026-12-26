//! One path for each reason that ends one.

use rcgen::{
    BasicConstraints, CertificateParams, CustomExtension, DnType, ExtendedKeyUsagePurpose,
    GeneralSubtree, IsCa, KeyUsagePurpose, NameConstraints, date_time_ymd,
};

use super::super::CertificatePathError;
use super::searching::{search, search_in};
use crate::x509::test_support::{EXAMPLE, SEQUENCE, der, oid, root, root_with};

/// Top, middle and service, where `change` makes the middle one.
fn with_middle(change: impl FnOnce(&mut CertificateParams)) -> Result<(), CertificatePathError> {
    let top = root("Top", |_| {});
    let middle = top.issue("Middle", change);
    search(&middle.service(|_| {}), &[&middle], &[&top]).map(|_| ())
}

type Change = fn(&mut CertificateParams);

fn critical(id: &[u64], value: Vec<u8>) -> CustomExtension {
    let mut extension = CustomExtension::from_oid_content(id, value);
    extension.set_criticality(true);
    extension
}

/// Whoever makes a token chooses what is in it, and a certificate that signed itself is no
/// anchor for being there.
#[test]
fn only_the_caller_names_an_anchor() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let none = search(&service, &[&top], &[]);
    assert_eq!(none, Err(CertificatePathError::NoIssuer));
    let another = root("Another", |_| {});
    let other = search(&service, &[&top], &[&another]);
    assert_eq!(other, Err(CertificatePathError::NoIssuer));
}

#[test]
fn an_anchor_is_known_by_its_key_and_not_by_its_name() {
    let top = root("Top", |_| {});
    let namesake = root("Top", |_| {});
    let refused = search(&top.service(|_| {}), &[], &[&namesake]);
    assert_eq!(refused, Err(CertificatePathError::BrokenSignature));
}

#[test]
fn a_certificate_in_between_may_be_missing() {
    let top = root("Top", |_| {});
    let middle = top.issue("Middle", |_| {});
    let refused = search(&middle.service(|_| {}), &[], &[&top]);
    assert_eq!(refused, Err(CertificatePathError::NoIssuer));
}

#[test]
fn who_may_not_issue_ends_the_path() {
    let changes: [(Change, &str); 4] = [
        (
            |params| params.is_ca = IsCa::NoCa,
            "it does not say that it may",
        ),
        (
            |params| params.is_ca = IsCa::ExplicitNoCa,
            "it says that it may not",
        ),
        (
            |params| params.key_usages = vec![KeyUsagePurpose::CrlSign],
            "its key is not for certificates",
        ),
        (
            |params| params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth],
            "it is for another purpose",
        ),
    ];
    for (change, reason) in changes {
        let refused = with_middle(change);
        assert_eq!(refused, Err(CertificatePathError::MayNotIssue(reason)));
    }
}

/// RFC 5280 §6.1 does not look at the certificate of an anchor. One of version 1 has no extensions,
/// so it does not say that it may either.
#[test]
fn an_anchor_that_issues_says_that_it_may() {
    let top = root("Top", |params| params.is_ca = IsCa::NoCa);
    let refused = search(&top.service(|_| {}), &[], &[&top]);
    let reason = "it does not say that it may";
    assert_eq!(refused, Err(CertificatePathError::MayNotIssue(reason)));
    assert!(search(&top, &[], &[&top]).is_ok());
}

#[test]
fn a_path_may_be_too_long_for_its_issuer() {
    let top = root("Top", |params| {
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    });
    assert!(search(&top.service(|_| {}), &[], &[&top]).is_ok());
    let middle = top.issue("Middle", |_| {});
    let refused = search(&middle.service(|_| {}), &[&middle], &[&top]);
    let reason = "the path below it is too long";
    assert_eq!(refused, Err(CertificatePathError::MayNotIssue(reason)));
}

#[test]
fn every_certificate_is_valid_at_the_time() {
    let ended = |params: &mut CertificateParams| params.not_after = date_time_ymd(2028, 6, 1);
    let later = |params: &mut CertificateParams| params.not_before = date_time_ymd(2028, 7, 1);
    let refused = Err(CertificatePathError::OutsideValidity);
    assert_eq!(with_middle(ended), refused);
    assert_eq!(with_middle(later), refused);

    let top = root("Top", ended);
    let by_ended = search(&top.service(|_| {}), &[], &[&top]);
    assert_eq!(by_ended.map(|_| ()), refused);
    let top = root("Top", |_| {});
    let itself = search(&top.service(ended), &[], &[&top]);
    assert_eq!(itself.map(|_| ()), refused);
}

#[test]
fn what_is_not_processed_is_not_passed_over() {
    let unknown = [1, 3, 6, 1, 4, 1, 32473, 1];
    let names = |params: &mut CertificateParams| {
        let common_name = {
            let mut name = rcgen::DistinguishedName::new();
            name.push(DnType::CommonName, "Another");
            name
        };
        params.name_constraints = Some(NameConstraints {
            permitted_subtrees: vec![GeneralSubtree::DirectoryName(common_name)],
            excluded_subtrees: Vec::new(),
        });
    };
    let refused = [
        with_middle(|params| {
            params
                .custom_extensions
                .push(critical(&unknown, vec![5, 0]))
        }),
        with_middle(names),
    ];
    for refused in refused {
        assert!(
            matches!(refused, Err(CertificatePathError::Unsupported(_))),
            "{refused:?}"
        );
    }
    let top = root("Top", |_| {});
    let service = top.service(|params| {
        params
            .custom_extensions
            .push(critical(&unknown, vec![5, 0]))
    });
    let refused = search(&service, &[], &[&top]);
    assert!(
        matches!(refused, Err(CertificatePathError::Unsupported(_))),
        "{refused:?}"
    );
}

/// RFC 5280 §4.2 wants a critical extension processed. One that cannot be read was not.
#[test]
fn what_is_critical_has_to_be_readable() {
    let top = root("Top", |_| {});
    let search_with = |last: u64, is_critical| {
        let service = top.service(|params| {
            // Without the ones that a service has, so that none is there twice.
            params.is_ca = IsCa::NoCa;
            params.key_usages.clear();
            params.custom_extensions.clear();
            let mut extension = critical(&[2, 5, 29, last], vec![5, 0]);
            extension.set_criticality(is_critical);
            params.custom_extensions.push(extension);
        });
        search(&service, &[], &[&top])
    };
    // Key usage, period for the key, other names, basic constraints, policies, extended key usage.
    for last in [15, 16, 17, 19, 32, 37] {
        assert!(search_with(last, false).is_ok(), "{last}");
        let refused = search_with(last, true);
        assert!(
            matches!(refused, Err(CertificatePathError::Malformed(_))),
            "{last}: {refused:?}"
        );
    }
}

/// Of a service, whoever reads the token has looked at it. Of an issuer, nothing says when it
/// signed.
#[test]
fn a_period_for_the_key_is_for_a_service() {
    let period = |is_critical| {
        let value = der(SEQUENCE, &[&der(0x81, &[b"20280401000000Z"])]);
        let mut extension = critical(&[2, 5, 29, 16], value);
        extension.set_criticality(is_critical);
        extension
    };
    let top = root("Top", |_| {});
    let service = top.service(|params| params.custom_extensions.push(period(true)));
    assert!(search(&service, &[], &[&top]).is_ok());
    let refused = with_middle(|params| params.custom_extensions.push(period(true)));
    assert!(
        matches!(refused, Err(CertificatePathError::Unsupported(_))),
        "{refused:?}"
    );
    assert_eq!(
        with_middle(|params| params.custom_extensions.push(period(false))),
        Ok(())
    );
}

/// RFC 3739 §3.2.6: in a critical extension each statement is critical.
#[test]
fn a_claim_to_be_qualified_changes_nothing_and_a_limit_does() {
    let statements = |ids: &[&str]| {
        let statements: Vec<_> = ids.iter().map(|id| der(SEQUENCE, &[&oid(id)])).collect();
        let value = der(SEQUENCE, &[&statements.concat()]);
        with_middle(|params| {
            let id = [1, 3, 6, 1, 5, 5, 7, 1, 3];
            params.custom_extensions.push(critical(&id, value));
        })
    };
    let (qualified, limit) = ("0.4.0.1862.1.1", "0.4.0.1862.1.2");
    assert_eq!(statements(&[qualified, "0.4.0.19422.1.1"]), Ok(()));
    for ids in [&[limit][..], &[qualified, limit], &[EXAMPLE]] {
        let refused = statements(ids);
        assert!(
            matches!(refused, Err(CertificatePathError::Unsupported(_))),
            "{ids:?}: {refused:?}"
        );
    }
}

/// RFC 5280 §4.2.1.4. It names two qualifiers, and wants a critical extension with one that is
/// not understood refused.
#[test]
fn a_policy_may_say_where_to_read_more_and_nothing_unknown() {
    let policy = |qualifier: Option<(&str, &[u8])>, is_critical| {
        let qualifier = qualifier.map(|(id, value)| {
            let qualifier = der(SEQUENCE, &[&oid(id), value]);
            der(SEQUENCE, &[&qualifier])
        });
        let policy = der(SEQUENCE, &[&oid(EXAMPLE), &qualifier.unwrap_or_default()]);
        with_middle(|params| {
            let value = der(SEQUENCE, &[&policy]);
            let mut extension = critical(&[2, 5, 29, 32], value);
            extension.set_criticality(is_critical);
            params.custom_extensions.push(extension);
        })
    };
    let (address, notice) = ("1.3.6.1.5.5.7.2.1", "1.3.6.1.5.5.7.2.2");
    let link = der(0x16, &[b"http://example.com/"]);
    let text = der(SEQUENCE, &[&der(0x0c, &[b"For time-stamps"])]);
    for known in [None, Some((address, &link[..])), Some((notice, &text))] {
        assert_eq!(policy(known, true), Ok(()), "{known:?}");
    }
    // Each of the two has its own type, and one of them has to be there.
    for unknown in [
        (EXAMPLE, &link[..]),
        (address, &text),
        (notice, &link),
        (address, &[]),
    ] {
        assert_eq!(policy(Some(unknown), false), Ok(()), "{unknown:?}");
        let refused = policy(Some(unknown), true);
        assert!(
            matches!(refused, Err(CertificatePathError::Unsupported(_))),
            "{unknown:?}: {refused:?}"
        );
    }
    // A letter outside of ASCII in the address, and a notice that ends too early.
    let (no_link, no_text) = (der(0x16, &[&[0xff]]), der(SEQUENCE, &[&[0x0c, 9]]));
    for unreadable in [(address, &no_link[..]), (notice, &no_text)] {
        assert_eq!(policy(Some(unreadable), false), Ok(()), "{unreadable:?}");
        let refused = policy(Some(unreadable), true);
        assert!(
            matches!(refused, Err(CertificatePathError::Malformed(_))),
            "{unreadable:?}: {refused:?}"
        );
    }
}

/// Eight certificates, with the service and the anchor.
#[test]
fn a_path_is_followed_for_eight_certificates() {
    let mut issuers = vec![root("0", |_| {})];
    for place in 1..=7 {
        let next = issuers[place - 1].issue(&place.to_string(), |_| {});
        issuers.push(next);
    }
    let search_below = |place: usize| {
        let between: Vec<_> = issuers[1..=place].iter().collect();
        search(&issuers[place].service(|_| {}), &between, &[&issuers[0]])
    };
    assert_eq!(search_below(6).expect("a path").certificates().len(), 8);
    assert_eq!(search_below(7), Err(CertificatePathError::TooLong));
}

#[test]
fn a_changed_bit_ends_the_path() {
    let top = root("Top", |_| {});
    let mut middle = top.issue("Middle", |_| {});
    let service = middle.service(|_| {});
    for place in 0..middle.certificate.len() {
        middle.certificate[place] ^= 1 << (place % 8);
        assert!(
            search(&service, &[&middle], &[&top]).is_err(),
            "byte {place}"
        );
        middle.certificate[place] ^= 1 << (place % 8);
    }
    assert!(search(&service, &[&middle], &[&top]).is_ok());
}

/// Certificates that all issue each other, and none leads to the anchor.
#[test]
fn a_search_without_end_is_given_up() {
    let top = root("Top", |_| {});
    let first = root("Ring", |_| {});
    let service = first.service(|_| {});
    let ring: Vec<_> = (0..12)
        .map(|_| root_with("Ring", first.copy_of_key(), |_| {}))
        .collect();
    let ring: Vec<_> = ring.iter().collect();
    let refused = search(&service, &ring, &[&top]);
    assert_eq!(refused, Err(CertificatePathError::TooMany));
    // A hundred that lead nowhere are tried to the end, and one more is not.
    let nowhere = root("Nowhere", |_| {});
    let dead_ends: Vec<_> = (0..101)
        .map(|_| nowhere.certify("Ring", first.copy_of_key(), |_| {}))
        .map(|end| end.certificate)
        .collect();
    for (count, expected) in [
        (100, CertificatePathError::NoIssuer),
        (101, CertificatePathError::TooMany),
    ] {
        let refused = search_in(&service, &dead_ends[..count], &[], &[&top]);
        assert_eq!(refused, Err(expected), "{count}");
    }
}
