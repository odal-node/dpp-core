#![no_main]
//! Fuzz reading an RFC 3161 time-stamp token. A token arrives with a signature or a file that
//! somebody else made.
//! Property: `read_time_stamp_token` never panics, and never returns another time or policy
//! for the certificate of a service than the one that service signed. Anybody can sign with a
//! certificate of their own, so a token that is accepted is no failure in itself.

use std::sync::LazyLock;

use dpp_crypto::time_stamp::{TimeStampStatement, read_time_stamp_token};
use libfuzzer_sys::fuzz_target;

/// What the seeds were made for.
const STAMPED: &[u8] =
    include_bytes!("../../crates/dpp-crypto/src/time_stamp/fixtures/letters.txt");

/// Tokens of services whose keys are not kept.
const TOKENS: [&[u8]; 5] = [
    include_bytes!("../seeds/time_stamp_token/openssl-older-name"),
    include_bytes!("../seeds/time_stamp_token/openssl-p384"),
    include_bytes!("../seeds/time_stamp_token/openssl-p521"),
    include_bytes!("../seeds/time_stamp_token/openssl-rsa"),
    include_bytes!("../seeds/time_stamp_token/openssl-rsa-pss"),
];

static GENUINE: LazyLock<Vec<TimeStampStatement>> = LazyLock::new(|| {
    let read = |token| read_time_stamp_token(token, STAMPED.trim_ascii());
    let genuine = TOKENS.into_iter().map(read);
    genuine.map(|token| token.expect("a time-stamp")).collect()
});

fuzz_target!(|data: &[u8]| {
    let Ok(statement) = read_time_stamp_token(data, STAMPED.trim_ascii()) else {
        return;
    };
    for genuine in GENUINE.iter() {
        if statement.certificate() == genuine.certificate() {
            assert_eq!(statement.time(), genuine.time());
            assert_eq!(statement.policy(), genuine.policy());
        }
    }
});
