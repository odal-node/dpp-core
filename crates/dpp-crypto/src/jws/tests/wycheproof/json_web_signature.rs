//! Whole JSON Web Signatures against third-party vectors.
//!
//! **Wycheproof** `json_web_signature_test.json` (C2SP): tokens with a JWK each, and the
//! verdict a verifier must give. Where the other two files here test the signature
//! arithmetic, this one tests what stands around it: the header, the encoding, the `alg`
//! and what the key says it is for. Vendored from the Wycheproof repository's test
//! vectors, byte for byte the file at commit `e0df04e0c033f2d25c5051dd06230336c7822358`
//! (2025-10-07), the last commit that changed it. Its git blob is
//! `cdb1c77a770b72e340d6c1e2ed502b86628e9438`, and its SHA-256
//! `8e687a06fe8359f4ec51480f1a9f73c8faebd6f4c01b818b843b44eee54fd5d9`. Licence: Apache
//! License 2.0, the same licence as this crate, whose `LICENSE` ships with it.

use serde_json::Value;

use super::super::super::public_key::PublicKey;
use super::super::super::verifier::verify_jws;

/// Every case whose key is of a kind this crate reads gets the verdict the file records.
/// The others use HMAC, RSA or another curve. They are counted, so that a kind of key
/// added later brings its cases with it.
#[test]
fn every_wycheproof_jws_case_for_our_keys_gets_its_recorded_verdict() {
    let corpus: Value = serde_json::from_str(include_str!(
        "../fixtures/wycheproof_json_web_signature_test.json"
    ))
    .expect("the corpus parses");

    let (mut valid, mut invalid, mut other_keys) = (0, 0, 0);
    for group in corpus["testGroups"].as_array().expect("groups") {
        // A group for a shared secret has no public key.
        let jwk = group.get("public").unwrap_or(&group["private"]);
        let is_ours = PublicKey::from_jwk_for_any_use(jwk).is_some();
        let key = PublicKey::from_jwk(jwk);
        for case in group["tests"].as_array().expect("cases") {
            if !is_ours {
                other_keys += 1;
                continue;
            }
            // Some cases are the JSON serialization, which is not a compact JWS.
            let jws = case["jws"]
                .as_str()
                .map_or_else(|| case["jws"].to_string(), str::to_owned);
            let accepted = key
                .as_ref()
                .is_some_and(|key| verify_jws(&jws, key).is_ok());
            let expected = match case["result"].as_str() {
                Some("valid") => true,
                Some("invalid") => false,
                other => panic!("{}: an unknown verdict {other:?}", case["tcId"]),
            };
            assert_eq!(accepted, expected, "{}: {}", case["tcId"], case["comment"]);
            if expected {
                valid += 1;
            } else {
                invalid += 1;
            }
        }
    }
    assert_eq!((valid, invalid, other_keys), (4, 39, 358));
    assert_eq!(corpus["numberOfTests"], valid + invalid + other_keys);
}
