//! One token for each reason to refuse one.

use proptest::prelude::*;
use rcgen::{CustomExtension, KeyUsagePurpose};
use sha2::{Digest, Sha384};

use super::super::{TimeStampStatement, TimeStampTokenError, read_time_stamp_token};
use super::service::{
    CODE_SIGNING, CONTENT_TYPE, Draft, HashOf, MESSAGE_DIGEST, NAMED, NAMED_OLDER, TIME_STAMPING,
};
use crate::x509::test_support::{EXAMPLE, der, oid, root};

const STAMPED: &[u8] = b"the signature value of a JWS";

fn read(change: impl FnOnce(&mut Draft)) -> Result<TimeStampStatement, TimeStampTokenError> {
    let mut draft = Draft::good();
    change(&mut draft);
    read_time_stamp_token(&draft.token(STAMPED), STAMPED)
}

#[test]
fn the_token_every_test_starts_from_is_good() {
    let statement = read(|_| {}).expect("a time-stamp");
    assert_eq!(statement.time().to_rfc3339(), "2028-03-14T10:00:00+00:00");
    assert_eq!(statement.policy(), EXAMPLE);
}

#[test]
fn a_time_changed_after_signing_is_refused() {
    let refused = read(|draft| {
        draft.after_signing = |info| {
            let text = b"20280314100000Z";
            let place = info.windows(text.len()).position(|part| part == text);
            info[place.expect("the time")..][..4].copy_from_slice(b"2027");
        }
    });
    assert_eq!(refused, Err(TimeStampTokenError::Changed));
}

/// RFC 3161 §2.3: one usage, time-stamping, and critical.
#[test]
fn a_certificate_for_anything_else_is_refused() {
    let usages: [(&[&'static str], bool); 4] = [
        (&[], true),
        (&[CODE_SIGNING], true),
        (&[TIME_STAMPING, CODE_SIGNING], true),
        (&[TIME_STAMPING], false),
    ];
    for (usages, is_critical) in usages {
        let refused = read(|draft| {
            draft.usages = usages.to_vec();
            draft.is_critical = is_critical;
        });
        assert_eq!(
            refused,
            Err(TimeStampTokenError::NotForTimeStamping),
            "{usages:?}"
        );
    }
}

/// RFC 5280 §4.2.1.12: a purpose the key is not for is none.
#[test]
fn the_key_has_to_be_for_signing() {
    use KeyUsagePurpose::{
        ContentCommitment, CrlSign, DigitalSignature, KeyCertSign, KeyEncipherment,
    };
    for usages in [
        vec![DigitalSignature],
        vec![ContentCommitment],
        vec![KeyEncipherment, DigitalSignature],
    ] {
        assert!(read(|draft| draft.key_usages = usages).is_ok());
    }
    for usages in [vec![KeyEncipherment], vec![KeyCertSign, CrlSign]] {
        let refused = read(|draft| draft.key_usages = usages);
        assert_eq!(refused, Err(TimeStampTokenError::NotForTimeStamping));
    }
}

/// RFC 5280 §4.2. A caller who compares the certificate with a list of its own never asks for a
/// path, so this is not left to the path.
#[test]
fn a_certificate_with_an_unknown_critical_extension_is_not_judged() {
    let read = |is_critical| {
        let top = root("Top", |_| {});
        let service = top.service(|params| {
            let id = [1, 3, 6, 1, 4, 1, 32473, 1];
            let mut extension = CustomExtension::from_oid_content(&id, vec![5, 0]);
            extension.set_criticality(is_critical);
            params.custom_extensions.push(extension);
        });
        let token = Draft::good().token_of(&service.certificate, &service.key, STAMPED);
        read_time_stamp_token(&token, STAMPED)
    };
    assert!(read(false).is_ok());
    let refused = read(true);
    assert!(
        matches!(refused, Err(TimeStampTokenError::Unsupported(_))),
        "{refused:?}"
    );
}

/// Nobody signs which certificates come with a token.
#[test]
fn a_certificate_that_was_added_does_not_spoil_a_token() {
    // It fits the signer as well, by issuer and serial number, and is not the one that was signed.
    let twin = |certificate: &[u8]| {
        let mut twin = certificate.to_vec();
        *twin.last_mut().expect("a signature") ^= 1;
        twin
    };
    let statement = read(|draft| draft.before_certificate = twin).expect("a time-stamp");
    assert_eq!(statement.other_certificates().len(), 1);
    assert_ne!(statement.other_certificates()[0], statement.certificate());

    let statement = read(|draft| draft.before_certificate = |_| vec![0x30, 0]);
    assert!(
        statement
            .expect("a time-stamp")
            .other_certificates()
            .is_empty()
    );
}

#[test]
fn the_certificate_has_to_be_named_by_what_was_signed() {
    // RFC 5816 §2.2.1 allows either attribute, and both.
    for names in [vec![NAMED], vec![NAMED_OLDER], vec![NAMED_OLDER, NAMED]] {
        assert!(read(|draft| draft.names = names).is_ok());
    }
    // Where both are there, neither may name another certificate.
    let another: (_, HashOf) = (NAMED.0, |_| vec![7; 32]);
    let another_older: (_, HashOf) = (NAMED_OLDER.0, |_| vec![7; 20]);
    for names in [
        vec![],
        vec![another],
        vec![another_older],
        vec![NAMED_OLDER, another],
        vec![another_older, NAMED],
    ] {
        let refused = read(|draft| draft.names = names);
        assert_eq!(refused, Err(TimeStampTokenError::CertificateNotNamed));
    }
}

/// The certificate counts from the first moment of 1 January to that of 31 December 2028.
#[test]
fn a_time_outside_the_certificate_is_refused() {
    for time in [
        "20280101000000Z",
        "20280101000000.25Z",
        "20281230235959.75Z",
        "20281231000000Z",
    ] {
        assert!(read(|draft| draft.time = time).is_ok(), "{time}");
    }
    for time in [
        "20271231235959Z",
        "20271231235959.75Z",
        "20281231000000.25Z",
        "20281231000001Z",
        "19600101000000Z",
    ] {
        let refused = read(|draft| draft.time = time);
        assert_eq!(refused, Err(TimeStampTokenError::OutsideValidity), "{time}");
    }
}

/// A certificate counts for longer than its key may sign, and the token is of 14 March, 10:00.
#[test]
fn a_key_signs_in_its_own_period() {
    let within = |begin, end| read(|draft| draft.key_period = Some([begin, end]));
    assert!(within("20280101000000Z", "20280401000000Z").is_ok());
    assert!(within("20280314100000Z", "20280314100000Z").is_ok());
    for (begin, end) in [
        ("20280101000000Z", "20280314095959Z"),
        ("20280314100001Z", "20280401000000Z"),
    ] {
        let refused = within(begin, end);
        assert_eq!(refused, Err(TimeStampTokenError::OutsideValidity), "{end}");
    }
    let refused = read(|draft| {
        draft.key_period = Some(["20280314100000Z", "20280314100000Z"]);
        draft.time = "20280314100000.25Z";
    });
    assert_eq!(refused, Err(TimeStampTokenError::OutsideValidity));
}

#[test]
fn a_time_may_have_fractions_and_has_to_be_utc() {
    let statement = read(|draft| draft.time = "20280314100000.25Z").expect("a time-stamp");
    assert_eq!(statement.time().timestamp_subsec_millis(), 250);
    let statement = read(|draft| draft.time = "20280314100000.012345678Z").expect("a time-stamp");
    assert_eq!(statement.time().timestamp_subsec_nanos(), 12_345_678);
    for time in [
        "20280314100000",
        "20280314100000+0100",
        "2028031410Z",
        "2028031410000Z",
        "2028 3 14 10 0 0Z",
        "20280314100060Z",
        "20280314100000.Z",
        "20280314100000.2 Z",
        // RFC 3161 §2.4.2 has no zeros at the end of a fraction, and no fraction of nothing.
        "20280314100000.250Z",
        "20280314100000.0Z",
        "20281314100000Z",
        "",
    ] {
        let refused = read(|draft| draft.time = time);
        assert!(
            matches!(refused, Err(TimeStampTokenError::Malformed(_))),
            "{time}"
        );
    }
}

/// The second is after the end of the certificate, and would be the end itself if it was cut.
#[test]
fn a_time_finer_than_a_nanosecond_is_not_cut_to_one() {
    for time in ["20280314100000.0123456789Z", "20281231000000.0000000001Z"] {
        let refused = read(|draft| draft.time = time);
        assert!(
            matches!(refused, Err(TimeStampTokenError::Unsupported(_))),
            "{time}"
        );
    }
}

#[test]
fn what_is_not_understood_is_not_judged() {
    /// SHA-1.
    const OLD: &str = "1.3.14.3.2.26";
    let extension = |critical: &[u8]| {
        let extension = der(0x30, &[&oid(EXAMPLE), critical, &der(0x04, &[b"?"])]);
        der(0xa1, &[&extension])
    };
    let changes: [&dyn Fn(&mut Draft); 3] = [
        &|draft| draft.hash_algorithm = OLD,
        &|draft| draft.version = 2,
        &|draft| draft.after_time = extension(&[0x01, 0x01, 0xff]),
    ];
    for change in changes {
        let refused = read(change);
        assert!(
            matches!(refused, Err(TimeStampTokenError::Unsupported(_))),
            "{refused:?}"
        );
    }
    // An extension that is not critical may be passed over.
    assert!(read(|draft| draft.after_time = extension(&[])).is_ok());
}

/// RFC 3161 §2.4.2 has five members after the time. Each may be left out, and none may be there
/// twice, elsewhere or under another tag, where a critical extension would not be seen.
#[test]
fn what_follows_the_time_has_its_place() {
    let accuracy = der(0x30, &[&der(0x02, &[&[1]])]);
    let ordering = der(0x01, &[&[0xff]]);
    let nonce = der(0x02, &[&[9]]);
    let name = der(0xa0, &[&der(0x86, &[b"http://example.com/"])]);
    let extensions = |tag, critical: &[u8]| {
        let extension = der(0x30, &[&oid(EXAMPLE), critical, &der(0x04, &[b"?"])]);
        der(tag, &[&extension])
    };
    let harmless = extensions(0xa1, &[]);
    for good in [
        [&accuracy[..], &ordering, &nonce, &name, &harmless].concat(),
        [&ordering[..], &name].concat(),
        [&accuracy[..], &harmless].concat(),
        nonce.clone(),
    ] {
        assert!(read(|draft| draft.after_time = good).is_ok());
    }
    let critical = extensions(0x81, &[0x01, 0x01, 0xff]);
    for wrong in [
        critical,
        der(0xa2, &[]),
        der(0x0c, &[b"?"]),
        nonce.repeat(2),
        [&nonce[..], &accuracy].concat(),
        [&harmless[..], &name].concat(),
        harmless.repeat(2),
    ] {
        let refused = read(|draft| draft.after_time.clone_from(&wrong));
        assert!(
            matches!(refused, Err(TimeStampTokenError::Malformed(_))),
            "{wrong:?}: {refused:?}"
        );
    }
}

/// RFC 5652 §5.3. The signature is good, over the attributes that are there.
#[test]
fn signed_attributes_say_what_is_signed() {
    for left_out in [CONTENT_TYPE, MESSAGE_DIGEST] {
        let refused = read(|draft| draft.left_out = Some(left_out));
        assert!(
            matches!(&refused, Err(TimeStampTokenError::Malformed(what)) if what.contains("what is signed")),
            "{left_out}: {refused:?}"
        );
    }
}

/// RFC 8933 §3. The signature itself is good, with SHA-256 over what it signs.
#[test]
fn the_content_and_the_signature_have_one_hash() {
    const SHA_384: &str = "2.16.840.1.101.3.4.2.2";
    let refused = read(|draft| {
        draft.digest = (SHA_384, |content| Sha384::digest(content).to_vec());
    });
    assert!(
        matches!(refused, Err(TimeStampTokenError::Malformed(_))),
        "{refused:?}"
    );
}

/// RFC 5652 §5.3 wants them in DER. The signature is good, over the order they are in.
#[test]
fn signed_attributes_out_of_order_are_refused() {
    let refused = read(|draft| draft.is_in_order = false);
    assert!(
        matches!(&refused, Err(TimeStampTokenError::Malformed(what)) if what.contains("order")),
        "{refused:?}"
    );
}

#[test]
fn a_token_has_one_signer_and_its_certificate() {
    let changes: [fn(&mut Draft); 4] = [
        |draft| draft.signers = 0,
        |draft| draft.signers = 2,
        |draft| draft.has_certificate = false,
        |draft| draft.is_digest_twice = true,
    ];
    for change in changes {
        let refused = read(change);
        assert!(
            matches!(refused, Err(TimeStampTokenError::Malformed(_))),
            "{refused:?}"
        );
    }
}

proptest! {
    #[test]
    fn arbitrary_bytes_are_refused(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        prop_assert!(read_time_stamp_token(&bytes, STAMPED).is_err());
    }
}
