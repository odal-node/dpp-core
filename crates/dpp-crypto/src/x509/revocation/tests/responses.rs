//! OCSP responses.

use rcgen::{CertificateParams, CustomExtension, ExtendedKeyUsagePurpose, IsCa, date_time_ymd};

use super::super::{Revocation, RevocationReason, Standing};
use super::asking::by_response;
use crate::x509::test_support::{
    Authority, EXAMPLE, GOOD, ResponseDraft, SEQUENCE, UNKNOWN, critical, der, june, root,
};

const NO_CHECK: [u64; 10] = [1, 3, 6, 1, 5, 5, 7, 48, 1, 5];

/// The certificate of a responder.
fn responder(issuer: &Authority, change: impl FnOnce(&mut CertificateParams)) -> Authority {
    issuer.issue("Responder", |params| {
        make_responder(params);
        change(params);
    })
}

fn make_responder(params: &mut CertificateParams) {
    params.is_ca = IsCa::ExplicitNoCa;
    params.key_usages = vec![rcgen::KeyUsagePurpose::DigitalSignature];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::OcspSigning];
    let no_check = CustomExtension::from_oid_content(&NO_CHECK, vec![5, 0]);
    params.custom_extensions = vec![no_check];
}

#[test]
fn the_issuer_answers_for_a_certificate() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut draft = ResponseDraft::of(&service, &top);
    for is_sha_1 in [true, false] {
        draft.is_sha_1 = is_sha_1;
        assert_eq!(by_response(&service, &top, draft.write()), Standing::Good);
    }
    for (number, reason) in [
        (None, None),
        (Some(1), Some(RevocationReason::KeyCompromise)),
        (Some(5), Some(RevocationReason::CessationOfOperation)),
    ] {
        draft.revoke(june(10), number);
        let time = june(10);
        let expected = Standing::Revoked(Revocation { time, reason });
        assert_eq!(by_response(&service, &top, draft.write()), expected);
    }
}

#[test]
fn a_responder_answers_if_the_issuer_says_so() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let answer = |responder: &Authority| {
        let mut draft = ResponseDraft::of(&service, &top);
        draft.signer = responder;
        draft.certificates = vec![responder.certificate.clone()];
        by_response(&service, &top, draft.write())
    };
    assert_eq!(answer(&responder(&top, |_| {})), Standing::Good);

    let changes: [fn(&mut CertificateParams); 5] = [
        |params| params.extended_key_usages = vec![ExtendedKeyUsagePurpose::TimeStamping],
        |params| params.extended_key_usages = Vec::new(),
        |params| params.custom_extensions = Vec::new(),
        |params| params.key_usages = vec![rcgen::KeyUsagePurpose::KeyAgreement],
        // Before the time to judge by.
        |params| params.not_after = date_time_ymd(2028, 6, 15),
    ];
    for (place, change) in changes.into_iter().enumerate() {
        let standing = answer(&responder(&top, change));
        assert_eq!(standing, Standing::NoData, "change {place}");
    }
    // One of another issuer, with the same name and with another.
    for other in [root("Top", |_| {}), root("Another", |_| {})] {
        assert_eq!(answer(&responder(&other, |_| {})), Standing::NoData);
    }
    // The service itself, which has a certificate of the right issuer.
    assert_eq!(answer(&service), Standing::NoData);
}

/// Responders have a new certificate every few weeks. One that began after 15 June cannot say how
/// it was then, and what it says of a stolen key is true of every day.
#[test]
fn a_responder_from_later_can_say_that_a_certificate_was_revoked() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let responder = responder(&top, |params| {
        params.not_before = date_time_ymd(2028, 6, 18)
    });
    let mut draft = ResponseDraft::of(&service, &top);
    draft.signer = &responder;
    draft.certificates = vec![responder.certificate.clone()];
    draft.this_update = june(20);
    draft.next_update = Some(june(27));
    assert_eq!(by_response(&service, &top, draft.write()), Standing::NoData);
    draft.revoke(june(19), Some(1));
    let standing = by_response(&service, &top, draft.write());
    assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
    // Its certificate has to count when it answers.
    draft.this_update = june(17);
    assert_eq!(by_response(&service, &top, draft.write()), Standing::NoData);
}

/// Nobody signed which certificates come with a response. One key can have several, and the first
/// may have ended, or be one that cannot be read to the end.
#[test]
fn every_certificate_of_a_responder_is_looked_at() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let valid = responder(&top, |_| {});
    let another = |change: fn(&mut CertificateParams)| {
        top.certify("Responder", valid.copy_of_key(), |params| {
            make_responder(params);
            change(params);
        })
    };
    let ended = another(|params| params.not_after = date_time_ymd(2028, 6, 15));
    let no_period = another(|params| {
        let nothing = CustomExtension::from_oid_content(&[2, 5, 29, 16], vec![5, 0]);
        params.custom_extensions.push(nothing);
    });
    let no_usage = another(|params| {
        params.key_usages = Vec::new();
        let nothing = CustomExtension::from_oid_content(&[2, 5, 29, 15], vec![5, 0]);
        params.custom_extensions.push(nothing);
    });
    let mut draft = ResponseDraft::of(&service, &top);
    draft.signer = &valid;
    for first in [&ended, &no_period, &no_usage] {
        draft.certificates = vec![first.certificate.clone()];
        assert_eq!(by_response(&service, &top, draft.write()), Standing::NoData);
        for other in [&valid.certificate, &first.certificate] {
            draft.certificates.push(other.clone());
            assert_eq!(by_response(&service, &top, draft.write()), Standing::Good);
        }
    }
    draft.revoke(june(10), Some(1));
    draft.certificates = vec![ended.certificate.clone(), no_usage.certificate.clone()];
    let standing = by_response(&service, &top, draft.write());
    assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
}

#[test]
fn an_answer_is_about_one_certificate() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let other = top.service(|_| {});
    let draft = ResponseDraft::of(&other, &top);
    assert_eq!(by_response(&service, &top, draft.write()), Standing::NoData);
    // It names another issuer, and is signed by the right one.
    let another = root("Top", |_| {});
    let mut draft = ResponseDraft::of(&service, &another);
    draft.signer = &top;
    assert_eq!(by_response(&service, &top, draft.write()), Standing::NoData);
}

/// A responder that contradicts itself is taken at its worst, in either order.
#[test]
fn every_answer_in_a_response_counts() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut draft = ResponseDraft::of(&service, &top);
    draft.revoke(june(10), Some(1));
    let revoked = draft.statuses.remove(0);
    draft.revoke(june(10), Some(6));
    let on_hold = draft.statuses.remove(0);
    let good = GOOD.to_vec();
    let mut standing = |statuses: [&Vec<u8>; 2]| {
        draft.statuses = statuses.into_iter().cloned().collect();
        by_response(&service, &top, draft.write())
    };
    for statuses in [[&good, &revoked], [&revoked, &good], [&on_hold, &revoked]] {
        let standing = standing(statuses);
        assert!(matches!(standing, Standing::Revoked(_)), "{standing:?}");
    }
    assert_eq!(standing([&good, &on_hold]), Standing::OnHold);
    assert_eq!(standing([&on_hold, &good]), Standing::OnHold);
    let unknown = UNKNOWN.to_vec();
    assert_eq!(standing([&unknown, &good]), Standing::Good);
}

/// The answer is of 14 June.
#[test]
fn a_responder_answers_while_its_key_may_sign() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    for (end, expected) in [
        (b"20280614120000Z", Standing::Good),
        (b"20280614115959Z", Standing::NoData),
    ] {
        let responder = responder(&top, |params| {
            let period = der(SEQUENCE, &[&der(0x81, &[end])]);
            let period = CustomExtension::from_oid_content(&[2, 5, 29, 16], period);
            params.custom_extensions.push(period);
        });
        let mut draft = ResponseDraft::of(&service, &top);
        draft.signer = &responder;
        draft.certificates = vec![responder.certificate.clone()];
        assert_eq!(by_response(&service, &top, draft.write()), expected);
    }
}

#[test]
fn no_answer_is_not_a_good_one() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut draft = ResponseDraft::of(&service, &top);
    draft.statuses = vec![UNKNOWN.to_vec()];
    assert_eq!(
        by_response(&service, &top, draft.write()),
        Standing::NoData,
        "unknown"
    );
    let mut draft = ResponseDraft::of(&service, &top);
    draft.extensions = vec![critical(EXAMPLE, b"?")];
    assert_eq!(
        by_response(&service, &top, draft.write()),
        Standing::NoData,
        "critical"
    );
    // `tryLater`, and nothing with it.
    let try_later = vec![0x30, 3, 0x0a, 1, 3];
    assert_eq!(by_response(&service, &top, try_later), Standing::NoData);
}

#[test]
fn a_changed_bit_gives_no_other_answer() {
    let top = root("Top", |_| {});
    let service = top.service(|_| {});
    let mut draft = ResponseDraft::of(&service, &top);
    draft.revoke(june(10), Some(1));
    let response = draft.write();
    let good = by_response(&service, &top, response.clone());
    for place in 0..response.len() {
        let mut changed = response.clone();
        changed[place] ^= 1 << (place % 8);
        let standing = by_response(&service, &top, changed);
        assert!(
            standing == good || standing == Standing::NoData,
            "byte {place}"
        );
    }
}
