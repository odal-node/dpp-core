//! The canonicaliser against a second RFC 8785 implementation.
//!
//! `rfc8785.rs` holds the RFC's own examples, which pin a handful of values. This
//! compares [`canonicalize`] with `serde_json_canonicalizer`, a separate codebase, over
//! arbitrary JSON: any Unicode in keys and strings, every escape the RFC names, integers
//! up to the exact limit and finite doubles. A signature or a content hash made over bytes
//! that another implementation would not write is not one a relying party can check, and
//! the clear-JSON archive time-stamp of a JAdES signature is the case no external
//! validator judges.

use proptest::prelude::*;
use serde_json::{Number, Value};

use super::super::canonical::canonicalize;

/// Integers `canonicalize` accepts: it refuses any beyond ±(2^53 − 1).
const MAX_EXACT: i64 = (1 << 53) - 1;

fn arb_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        (-MAX_EXACT..=MAX_EXACT).prop_map(|n| Value::Number(n.into())),
        any::<f64>().prop_filter_map("a finite double", |x| Number::from_f64(x)
            .map(Value::Number)),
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
    #[test]
    fn both_implementations_write_the_same_bytes(value in arb_value()) {
        let ours = canonicalize(&value).expect("every generated integer is exact");
        let theirs = serde_json_canonicalizer::to_vec(&value).expect("a JSON value canonicalizes");
        prop_assert_eq!(
            String::from_utf8_lossy(&ours),
            String::from_utf8_lossy(&theirs)
        );
    }
}

/// The cases a generator reaches only by luck: the escapes of clause 3.2.2.2, characters
/// either side of the U+007F and U+2028 boundaries, and keys that sort differently by UTF-8
/// bytes and by UTF-16 code units (clause 3.2.3).
#[test]
fn both_implementations_agree_on_the_cases_the_rfc_singles_out() {
    let strings = [
        "",
        "\u{0}\u{1}\u{8}\u{9}\u{a}\u{c}\u{d}\u{1f}",
        "\"\\/",
        "\u{7f}\u{80}\u{2028}\u{2029}\u{fffd}",
        "é\u{1f600}\u{10000}\u{ffff}",
    ];
    for text in strings {
        let value = serde_json::json!({ text: [text, 1.5, 0, -0.0, 1e21, 1e-7, 4.5e2] });
        assert_eq!(
            canonicalize(&value).expect("canonicalizes"),
            serde_json_canonicalizer::to_vec(&value).expect("canonicalizes"),
            "{text:?}"
        );
    }

    // U+FFFF sorts after U+10000 by UTF-8 bytes and before it by UTF-16 code units.
    let value: Value = serde_json::from_str("{\"\\uffff\":1,\"\\ud800\\udc00\":2,\"a\":3}")
        .expect("surrogate pairs are valid JSON");
    assert_eq!(
        canonicalize(&value).expect("canonicalizes"),
        serde_json_canonicalizer::to_vec(&value).expect("canonicalizes"),
    );
}
