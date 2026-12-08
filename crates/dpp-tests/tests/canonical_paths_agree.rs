//! RFC 8785 output used by signatures and content hashes must agree.

use proptest::prelude::*;
use serde_json::{Number, Value};
use sha2::{Digest, Sha256};

fn arb_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(|value| Value::Number(value.into())),
        any::<u64>().prop_map(|value| Value::Number(value.into())),
        any::<f64>().prop_filter_map("finite double", |value| {
            Number::from_f64(value).map(Value::Number)
        }),
        any::<String>().prop_map(Value::String),
    ];
    leaf.prop_recursive(4, 48, 6, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..6).prop_map(Value::Array),
            prop::collection::hash_map(any::<String>(), inner, 0..6)
                .prop_map(|members| Value::Object(members.into_iter().collect())),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn content_hash_matches_the_signature_canonicalizer(value in arb_value()) {
        let canonical = dpp_crypto::jws::canonical::canonicalize(&value);
        let content_hash = dpp_rules::canonical::content_hash(&value);
        match (canonical, content_hash) {
            (Ok(bytes), Ok(hash)) => {
                prop_assert_eq!(hash, hex::encode(Sha256::digest(bytes)));
            }
            (Err(_), Err(_)) => {}
            (canonical, content_hash) => {
                prop_assert!(
                    false,
                    "canonicalization paths disagreed: signature={canonical:?}, hash={content_hash:?}"
                );
            }
        }
    }
}

#[test]
fn canonicalization_paths_agree_on_boundary_values_and_unicode_keys() {
    let values = [
        serde_json::json!({"negativeZero": -0.0, "nonBmp": {"𝄞": 1}}),
        serde_json::json!({"largePositive": 9_007_199_254_740_992_u64}),
        serde_json::json!({"largeNegative": -9_007_199_254_740_992_i64}),
        serde_json::json!({"keys": {"\u{10000}": 1, "\u{ffff}": 2}}),
    ];
    for value in values {
        let canonical = dpp_crypto::jws::canonical::canonicalize(&value);
        let content_hash = dpp_rules::canonical::content_hash(&value);
        match (canonical, content_hash) {
            (Ok(bytes), Ok(hash)) => {
                assert_eq!(hash, hex::encode(Sha256::digest(bytes)), "{value}");
            }
            (Err(_), Err(_)) => {}
            (canonical, content_hash) => panic!(
                "canonicalization paths disagreed for {value}: signature={canonical:?}, hash={content_hash:?}"
            ),
        }
    }
}
