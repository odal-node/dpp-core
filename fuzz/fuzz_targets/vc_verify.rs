#![no_main]
//! Fuzz credential-level verification through public JOSE, COSE, SD-JWT,
//! snapshot, and status-token entry points.
//! Property: tokens never panic and are not accepted under verification keys
//! whose private halves are unavailable. A verified envelope needs a verified
//! presentation first, so that path is reachable only if the presentation oracle fails.

use std::sync::LazyLock;

use chrono::DateTime;
use dpp_crypto::jws::PublicKey;
use dpp_vc::jose::{KeyBindingRequirement, VerifyOptions};
use dpp_vc::snapshot::SnapshotBound;
use dpp_vc::token_status_list::StatusListToken;
use dpp_vc::{
    jose::{
        verify_credential, verify_credential_cose, verify_credential_sd_jwt, verify_presentation,
        verify_presentation_cose, verify_presentation_sd_jwt,
    },
    verify_snapshot_bound,
};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

const NOW: i64 = 1_789_000_000;

static KEYS: LazyLock<[PublicKey; 4]> = LazyLock::new(|| {
    let key = |jwk: Value| PublicKey::from_jwk(&jwk).expect("a public key");
    [
        key(serde_json::json!({
            "kty": "OKP",
            "crv": "Ed25519",
            "x": "m4FM3_AWmxoTjYQMRJa88DtRmizWPMud7nzZ6COI5e8",
        })),
        key(serde_json::json!({
            "kty": "EC",
            "crv": "P-256",
            "x": "TDLl-iSYO_k_A2EebvhGxPQH1ti7XGi4qd4E0CJfulc",
            "y": "8rwdd8GZ_LOV91pOg_34PHO7QQA4ETLDhrGnvoKrb3o",
        })),
        key(serde_json::json!({
            "kty": "EC",
            "crv": "P-384",
            "x": "TrcusmKqkYsYLfBMjPDYFxJa_c1PwrYSw-nSEw1vsAt_FQV8mokOAuFMSC3Ba-Bq",
            "y": "c2krEf1O9jL7pFbpfs3PtmxX2IQZa5HrjftdelSfcD17zQFAMY0iQM8cIglDUcEN",
        })),
        key(serde_json::json!({
            "kty": "EC",
            "crv": "P-521",
            "x": "ACMMllf-qE2oRPusCcmE9JOiG0-0IFbR5lkecH1HSPh2vXb_M-CXpWEdWkx1suJAj61gRUvGg2jrIA9THI6y_JjR",
            "y": "AFf4vAtpjnv0WVz55HU2gWMAeYptbBqdB7rPDqcUkOE2Ql3sjTV_S0v-7KGFRAlK5rElMqaWe-k7rbuHIlDu6oeL",
        })),
    ]
});

fuzz_target!(|data: &[u8]| {
    let Some((&selector, input)) = data.split_first() else {
        return;
    };
    let key = &KEYS[usize::from(selector >> 4) % KEYS.len()];
    let options = VerifyOptions::new().at(NOW);
    let now_utc = DateTime::from_timestamp(NOW, 0).expect("fixed timestamp");
    let text = std::str::from_utf8(input).ok();

    match selector % 7 {
        0 => {
            if let Some(token) = text {
                assert!(
                    verify_credential(token, key, options).is_err(),
                    "credential verified under a key nobody can sign for: {token:?}"
                );
            }
        }
        1 => {
            if let Some(token) = text {
                assert!(
                    verify_presentation(token, key, options).is_err(),
                    "presentation verified under a key nobody can sign for: {token:?}"
                );
            }
        }
        2 => {
            assert!(verify_credential_cose(input, key, options).is_err());
            assert!(verify_presentation_cose(input, key, options).is_err());
        }
        3 => {
            if let Some(token) = text {
                let binding = KeyBindingRequirement::NotRequired;
                assert!(verify_credential_sd_jwt(token, key, options, &binding).is_err());
                assert!(verify_presentation_sd_jwt(token, key, options, &binding).is_err());
            }
        }
        4 => {
            if let Some(token) = text {
                assert!(
                    dpp_vc::sd_jwt_vc::verify(
                        token,
                        key,
                        "urn:example:vct",
                        now_utc,
                        None,
                        options,
                    )
                    .is_err()
                );
            }
        }
        5 => {
            let document = serde_json::from_slice::<Value>(input).unwrap_or(Value::Null);
            assert!(!matches!(
                verify_snapshot_bound(&document, key, now_utc),
                SnapshotBound::Current { .. } | SnapshotBound::Expired { .. }
            ));
        }
        _ => {
            if let Some(token) = text {
                assert!(StatusListToken::verify(token, key, now_utc).is_err());
            }
        }
    }
});
