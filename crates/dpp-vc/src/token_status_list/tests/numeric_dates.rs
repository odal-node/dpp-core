//! NumericDates that carry a fraction of a second.

use chrono::TimeZone;
use serde_json::json;

use super::super::{Status, StatusListToken};
use super::common::*;
use crate::test_support::generated;

#[test]
fn fractional_now_is_compared_with_fractional_numeric_dates() {
    let key = generated(dpp_crypto::jws::KeyAlgorithm::Ed25519);
    let whole_second = ISSUED_AT + 60;
    let fractional_now = chrono::Utc
        .timestamp_opt(whole_second, 500_000_000)
        .unwrap();
    let mut payload = claims(&list());
    payload["nbf"] = json!(whole_second as f64 + 0.25);
    payload["exp"] = json!(whole_second as f64 + 1.0);
    let signed = token(&key, &payload);

    let verified = StatusListToken::verify(&signed, &key.public_key(), fractional_now)
        .expect("now is after nbf and before exp");

    assert_eq!(
        verified.status(&reference(0), fractional_now),
        Ok(Status::Valid)
    );
}
