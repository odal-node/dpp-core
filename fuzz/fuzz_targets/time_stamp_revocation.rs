#![no_main]
//! Fuzz the revocation data a time-stamp token is judged with: CRLs and OCSP responses, which
//! come from a server over an unprotected connection or with a file.
//! Property: `TimeStampStatement::judge` never panics, and nothing that the issuer did not sign
//! makes a token hold. The service in the fixture was revoked, the seeds say so, and the
//! private keys were discarded when the certificates were made, so there is no data under
//! which its token holds.
//!
//! Bytes that begin like DER are taken as they are. Others name a seed and single bytes to
//! change in it, because that is where a missing check would show, and blind changes seldom
//! leave something that can be read.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::{DateTime, Utc};
use dpp_crypto::time_stamp::{
    RevocationData, TimeStampStatement, TimeStampVerdict, read_time_stamp_token,
};
use libfuzzer_sys::fuzz_target;

const TOKEN: &str = include_str!("../fixtures/time_stamp_revocation/token.txt");
const ISSUER: &str = include_str!("../fixtures/time_stamp_revocation/issuer.txt");

static WORLD: LazyLock<(TimeStampStatement, [Vec<u8>; 1], DateTime<Utc>)> = LazyLock::new(|| {
    let bytes = |text: &str| {
        let letters: String = text.split_whitespace().collect();
        STANDARD.decode(letters).expect("base64")
    };
    let token = read_time_stamp_token(&bytes(TOKEN), b"the signature value of a JWS");
    let at = "2028-06-15T12:00:00Z".parse().expect("a time");
    (token.expect("a time-stamp"), [bytes(ISSUER)], at)
});

const SIGNED: [&[u8]; 3] = [
    include_bytes!("../seeds/time_stamp_revocation/revocation-list"),
    include_bytes!("../seeds/time_stamp_revocation/response-of-the-issuer"),
    include_bytes!("../seeds/time_stamp_revocation/response-of-a-responder"),
];

/// The tag every list and every response begins with.
const SEQUENCE: u8 = 0x30;

fn revocation_data(data: &[u8]) -> Vec<u8> {
    let (which, changes) = match data {
        [SEQUENCE, ..] | [] => return data.to_vec(),
        [which, changes @ ..] => (usize::from(*which), changes),
    };
    let mut bytes = SIGNED[which % SIGNED.len()].to_vec();
    for change in changes.chunks_exact(3) {
        let place = usize::from(u16::from_be_bytes([change[0], change[1]]));
        let length = bytes.len();
        bytes[place % length] = change[2];
    }
    bytes
}

fuzz_target!(|data: &[u8]| {
    let (statement, anchors, at) = &*WORLD;
    let data = [revocation_data(data)];
    let revocation = RevocationData {
        lists: &data,
        responses: &data,
        longest_age: None,
    };
    let verdict = statement.judge(&[], anchors, &revocation, *at);
    assert!(
        !matches!(verdict, TimeStampVerdict::Holds(_)),
        "a token of a revoked service holds: {verdict:?}"
    );
});
