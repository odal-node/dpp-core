//! Tokens this crate did not make: seven by OpenSSL, and one that a public service gave for the
//! same random text.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::super::{
    CertificatePathError, RevocationData, TimeStampStatement, TimeStampTokenError,
    TimeStampVerdict, Undetermined, read_time_stamp_token,
};

use crate::x509::test_support::root;

const STAMPED: &str = include_str!("../fixtures/letters.txt");
const OPENSSL_RSA: &str = include_str!("../fixtures/openssl-rsa.txt");
/// ECDSA on P-384, a SHA-512 imprint, and a time with fractions of a second.
const OPENSSL_P384: &str = include_str!("../fixtures/openssl-p384.txt");
/// It names its certificate by the older attribute alone, as some public services do.
const OPENSSL_OLDER_NAME: &str = include_str!("../fixtures/openssl-older-name.txt");
/// RSA-3072 with the longest salt there is room for, 350 octets.
const OPENSSL_RSA_PSS: &str = include_str!("../fixtures/openssl-rsa-pss.txt");
const OPENSSL_P521: &str = include_str!("../fixtures/openssl-p521.txt");
/// An issuer signed the certificate of this service with RSASSA-PSS. The certificate of the
/// issuer is in the token, and the root that signed that one, on P-521, is apart.
const OPENSSL_ISSUERS: &str = include_str!("../fixtures/openssl-issuers.txt");
const OPENSSL_ISSUERS_ROOT: &str = include_str!("../fixtures/openssl-issuers-root.txt");
const OPENSSL_RSA_1024: &str = include_str!("../fixtures/openssl-rsa-1024.txt");
/// RSA-4096 with SHA-256. The certificates of its issuers are in it too.
const DIGICERT: &str = include_str!("../fixtures/digicert.txt");
/// Each with the minute it states.
const GOOD: [(&str, &str); 7] = [
    (OPENSSL_RSA, "11:34"),
    (OPENSSL_P384, "11:34"),
    (DIGICERT, "11:34"),
    (OPENSSL_OLDER_NAME, "15:43"),
    (OPENSSL_RSA_PSS, "15:43"),
    (OPENSSL_P521, "15:43"),
    (OPENSSL_ISSUERS, "15:43"),
];

fn bytes(token: &str) -> Vec<u8> {
    let letters: String = token.split_whitespace().collect();
    STANDARD.decode(letters).expect("base64")
}

fn read(token: &[u8]) -> Result<TimeStampStatement, TimeStampTokenError> {
    read_time_stamp_token(token, STAMPED.trim().as_bytes())
}

#[test]
fn they_are_read() {
    for (token, minute) in GOOD {
        let statement = read(&bytes(token)).expect("a time-stamp");
        let stated = statement.time().format("%Y-%m-%d %H:%M").to_string();
        assert_eq!(stated, format!("2026-12-25 {minute}"));
        assert!(!statement.certificate().is_empty() && statement.policy().contains('.'));
    }
}

#[test]
fn a_token_is_for_its_bytes_only() {
    for (token, _) in GOOD {
        let refused = read_time_stamp_token(&bytes(token), b"other bytes");
        assert_eq!(refused, Err(TimeStampTokenError::OtherBytes));
    }
}

/// A changed bit is refused, or it is in a part that nobody signed and changes nothing that is
/// returned but the list of other certificates. No bit gives another time under the same
/// certificate.
#[test]
fn a_changed_bit_gives_no_other_statement() {
    for token in [
        OPENSSL_RSA,
        OPENSSL_P384,
        OPENSSL_OLDER_NAME,
        OPENSSL_RSA_PSS,
        OPENSSL_P521,
    ] {
        let token = bytes(token);
        let good = read(&token).expect("a time-stamp");
        for place in 0..token.len() {
            let mut changed = token.clone();
            changed[place] ^= 1 << (place % 8);
            if let Ok(statement) = read(&changed) {
                assert_eq!(statement, good, "byte {place}");
            }
        }
    }
}

/// The length of the salt stands outside what is signed. A signature counts for the one it was
/// made with, and no other is looked for.
#[test]
fn the_salt_is_as_long_as_the_token_says() {
    let mut token = bytes(OPENSSL_RSA_PSS);
    let length = [0xa2, 4, 2, 2, 0x01, 0x5e];
    let place = token.windows(6).position(|part| part == length);
    token[place.expect("the length") + 5] = 0x5d;
    assert_eq!(read(&token), Err(TimeStampTokenError::BrokenSignature));
}

#[test]
fn a_cut_token_is_refused() {
    let token = bytes(OPENSSL_P384);
    for end in 0..token.len() {
        assert!(read(&token[..end]).is_err(), "{end} bytes");
    }
    let mut longer = token;
    longer.push(0);
    assert!(read(&longer).is_err());
}

#[test]
fn a_short_rsa_key_is_refused() {
    let refused = read(&bytes(OPENSSL_RSA_1024));
    assert_eq!(refused, Err(TimeStampTokenError::WeakKey));
}

#[test]
fn the_issuers_in_a_token_are_returned() {
    let others = |token| {
        read(&bytes(token))
            .expect("a time-stamp")
            .other_certificates
    };
    assert_eq!(others(OPENSSL_RSA).len(), 0);
    assert_eq!(others(DIGICERT).len(), 2);
}

/// The token brings two issuers, and one that issued those is not in it.
#[test]
fn the_certificate_of_a_public_service_leads_to_its_issuers() {
    let statement = read(&bytes(DIGICERT)).expect("a time-stamp");
    let paths = |anchor: &Vec<u8>, day: &str| {
        let at = format!("{day}T00:00:00Z").parse().expect("a time");
        statement.find_path(&[], std::slice::from_ref(anchor), at)
    };
    let mut lengths: Vec<_> = statement
        .other_certificates
        .iter()
        .map(|anchor| {
            paths(anchor, "2026-12-26")
                .expect("a path")
                .certificates()
                .len()
        })
        .collect();
    lengths.sort_unstable();
    assert_eq!(lengths, [2, 3]);

    // The upper of the two ends on 9 November 2031, and the certificate of the service in 2037.
    let refused: Vec<_> = statement
        .other_certificates
        .iter()
        .filter_map(|anchor| paths(anchor, "2031-11-10").err())
        .collect();
    assert_eq!(refused, [CertificatePathError::OutsideValidity]);

    let another = read(&bytes(OPENSSL_RSA)).expect("a time-stamp").certificate;
    let refused = paths(&another, "2026-12-26");
    assert_eq!(refused, Err(CertificatePathError::NoIssuer));
}

#[test]
fn a_path_goes_over_rsassa_pss_and_p_521() {
    let statement = read(&bytes(OPENSSL_ISSUERS)).expect("a time-stamp");
    let at = "2026-12-26T00:00:00Z".parse().expect("a time");
    let path = statement.find_path(&[], &[bytes(OPENSSL_ISSUERS_ROOT)], at);
    assert_eq!(path.expect("a path").certificates().len(), 3);
}

/// Whoever made the token chose what is in it, and the caller chose what comes with it.
#[test]
fn what_a_token_is_filled_with_does_not_hide_what_the_caller_has() {
    let mut statement = read(&bytes(OPENSSL_ISSUERS)).expect("a time-stamp");
    let at = "2026-12-26T00:00:00Z".parse().expect("a time");
    let namesake = root("An example issuer", |_| {}).certificate;
    // The same one again and again would count once.
    let namesakes = (0..101).map(|number| {
        let mut namesake = namesake.clone();
        *namesake.last_mut().expect("a signature") = number;
        namesake
    });
    let issuer = std::mem::replace(&mut statement.other_certificates, namesakes.collect());
    let anchors = [bytes(OPENSSL_ISSUERS_ROOT)];
    let without = statement.find_path(&[], &anchors, at);
    assert_eq!(without, Err(CertificatePathError::TooMany));
    assert!(statement.find_path(&issuer, &anchors, at).is_ok());
}

/// Lists of the two issuers, signed with RSASSA-PSS and on P-521.
#[test]
fn a_token_holds_with_the_lists_of_its_issuers() {
    let statement = read(&bytes(OPENSSL_ISSUERS)).expect("a time-stamp");
    let anchors = [bytes(OPENSSL_ISSUERS_ROOT)];
    let judge = |lists: &[Vec<u8>]| {
        let at = "2026-12-26T00:00:00Z".parse().expect("a time");
        let data = RevocationData {
            lists,
            ..RevocationData::default()
        };
        statement.judge(&[], &anchors, &data, at)
    };
    let lists = [
        bytes(include_str!("../fixtures/openssl-issuers-list.txt")),
        bytes(include_str!("../fixtures/openssl-issuers-root-list.txt")),
    ];
    let verdict = judge(&lists);
    assert!(matches!(verdict, TimeStampVerdict::Holds(_)), "{verdict:?}");
    for one in &lists {
        let verdict = judge(std::slice::from_ref(one));
        let missing = TimeStampVerdict::Undetermined(Undetermined::NoRevocationData);
        assert_eq!(verdict, missing);
    }
}
