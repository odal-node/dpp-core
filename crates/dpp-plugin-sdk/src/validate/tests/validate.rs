//! Tests of the `validate` module.

use super::super::*;
use dpp_plugin_traits::PluginError;
use serde_json::{Value, json};

#[test]
fn collects_all_failures() {
    let input = json!({ "gtin": "12-34", "voltage": -1.0 });
    let err = Validator::new(&input)
        .require_gtin("gtin")
        .require_positive("voltage")
        .require_str("name")
        .finish()
        .unwrap_err();
    match err {
        PluginError::ValidationErrors(errs) => assert_eq!(errs.len(), 3),
        other => panic!("expected ValidationErrors, got {other:?}"),
    }
}

#[test]
fn valid_input_passes() {
    let input = json!({
        "gtin": "12345678901231",
        "country": "DE",
        "pct": 42.0,
        "count": 3,
        "flag": true,
        "items": [1]
    });
    assert!(
        Validator::new(&input)
            .require_gtin("gtin")
            .require_country("country")
            .require_pct("pct")
            .require_positive_int("count")
            .require_bool("flag")
            .require_non_empty_array("items")
            .finish()
            .is_ok()
    );
}

#[test]
fn enum_and_country_and_pct_bounds() {
    let input = json!({ "cls": "Z", "country": "de", "pct": 150.0 });
    let err = Validator::new(&input)
        .require_enum("cls", &["A", "B"])
        .require_country("country")
        .require_pct("pct")
        .finish()
        .unwrap_err();
    match err {
        PluginError::ValidationErrors(errs) => assert_eq!(errs.len(), 3),
        other => panic!("expected ValidationErrors, got {other:?}"),
    }
}

#[test]
fn gtin_invalid_check_digit_is_rejected() {
    // "12345678901234" — correct digits, correct length, but check digit should be 1, not 4.
    let input = json!({ "gtin": "12345678901234" });
    let err = Validator::new(&input)
        .require_gtin("gtin")
        .finish()
        .unwrap_err();
    match err {
        PluginError::ValidationErrors(errs) => {
            assert_eq!(errs.len(), 1);
            assert_eq!(errs[0].code, "checksum");
        }
        other => panic!("expected ValidationErrors, got {other:?}"),
    }
}

#[test]
fn gtin_valid_check_digit_passes() {
    // "12345678901231" — check digit = 1, matches GS1 calculation.
    let input = json!({ "gtin": "12345678901231" });
    assert!(Validator::new(&input).require_gtin("gtin").finish().is_ok());
}

#[test]
fn country_not_in_iso_list_is_rejected() {
    // "XX" has the right format (2 uppercase letters) but is not an assigned code.
    let input = json!({ "country": "XX" });
    let err = Validator::new(&input)
        .require_country("country")
        .finish()
        .unwrap_err();
    match err {
        PluginError::ValidationErrors(errs) => {
            assert_eq!(errs.len(), 1);
            assert_eq!(errs[0].code, "invalid");
        }
        other => panic!("expected ValidationErrors, got {other:?}"),
    }
}

#[test]
fn country_valid_iso_code_passes() {
    for code in ["DE", "NO", "FR", "US", "JP"] {
        let input = json!({ "country": code });
        assert!(
            Validator::new(&input)
                .require_country("country")
                .finish()
                .is_ok(),
            "{code} should be a valid ISO 3166-1 alpha-2 code"
        );
    }
}

#[test]
fn optional_pct_absent_is_ok_present_out_of_range_fails() {
    let ok = json!({});
    assert!(Validator::new(&ok).optional_pct("x").finish().is_ok());
    let bad = json!({ "x": 101.0 });
    assert!(Validator::new(&bad).optional_pct("x").finish().is_err());
}

#[test]
fn optional_range_absent_ok_present_bounded() {
    // Absent → ok (the field's absence is meaningful).
    assert!(
        Validator::new(&json!({}))
            .optional_range("s", 0.0, 10.0)
            .finish()
            .is_ok()
    );
    // In range → ok.
    assert!(
        Validator::new(&json!({ "s": 6.0 }))
            .optional_range("s", 0.0, 10.0)
            .finish()
            .is_ok()
    );
    // Out of range → err (the fail-open case the plugins guard against).
    for bad in [json!({ "s": 999999.0 }), json!({ "s": -1.0 })] {
        assert!(
            Validator::new(&bad)
                .optional_range("s", 0.0, 10.0)
                .finish()
                .is_err()
        );
    }
}

#[test]
fn optional_non_negative_absent_ok_negative_fails() {
    assert!(
        Validator::new(&json!({}))
            .optional_non_negative("c")
            .finish()
            .is_ok()
    );
    assert!(
        Validator::new(&json!({ "c": 0.0 }))
            .optional_non_negative("c")
            .finish()
            .is_ok()
    );
    assert!(
        Validator::new(&json!({ "c": -999.0 }))
            .optional_non_negative("c")
            .finish()
            .is_err()
    );
}

/// The codes one check reports for `input`, in order.
fn codes(input: Value, check: impl Fn(&mut Validator)) -> Vec<String> {
    let mut validator = Validator::new(&input);
    check(&mut validator);
    match validator.finish() {
        Ok(()) => vec![],
        Err(PluginError::ValidationErrors(errors)) => errors.into_iter().map(|e| e.code).collect(),
        Err(other) => panic!("expected ValidationErrors, got {other:?}"),
    }
}

/// A value that is there as the wrong type is not a missing value.
///
/// Ten checks said it was, one said `invalid_type` and three `out_of_range`, so a
/// sender was told to supply a field the document already had.
#[test]
fn an_absent_value_and_one_of_the_wrong_type_have_different_codes() {
    type Check = (&'static str, fn(&mut Validator));
    let required: [Check; 12] = [
        ("str", |v| _ = v.require_str("x")),
        ("enum", |v| _ = v.require_enum("x", &["a"])),
        ("gtin", |v| _ = v.require_gtin("x")),
        ("identifier", |v| _ = v.require_product_identifier("x")),
        ("country", |v| _ = v.require_country("x")),
        ("positive", |v| _ = v.require_positive("x")),
        ("non_negative", |v| _ = v.require_non_negative("x")),
        ("pct", |v| _ = v.require_pct("x")),
        ("positive_int", |v| _ = v.require_positive_int("x")),
        ("bool", |v| _ = v.require_bool("x")),
        ("array", |v| _ = v.require_non_empty_array("x")),
        ("object", |v| _ = v.require_object("x")),
    ];
    let optional: [Check; 4] = [
        ("positive_int", |v| _ = v.optional_positive_int("x")),
        ("pct", |v| _ = v.optional_pct("x")),
        ("range", |v| _ = v.optional_range("x", 0.0, 1.0)),
        ("non_negative", |v| _ = v.optional_non_negative("x")),
    ];
    // No check takes a list holding a list for what it asks for, except the array
    // check, which is given a string.
    let wrong = |name: &str| match name {
        "array" => json!({ "x": "text" }),
        _ => json!({ "x": [[]] }),
    };
    for (name, check) in required {
        assert_eq!(codes(json!({}), check), ["missing"], "{name}, absent");
        assert_eq!(
            codes(json!({ "x": null }), check),
            ["missing"],
            "{name}, null"
        );
        assert_eq!(codes(wrong(name), check), ["type"], "{name}, wrong type");
    }
    for (name, check) in optional {
        assert!(codes(json!({}), check).is_empty(), "{name}, absent");
        assert!(
            codes(json!({ "x": null }), check).is_empty(),
            "{name}, null"
        );
        assert_eq!(codes(wrong(name), check), ["type"], "{name}, wrong type");
    }
}

#[test]
fn a_member_of_the_identifier_of_the_wrong_type_is_not_missing() {
    for (identifier, member) in [
        (json!({ "scheme": 1 }), "scheme"),
        (
            json!({ "scheme": "gs1", "gtin": 9506000134352_u64 }),
            "gtin",
        ),
        (json!({ "scheme": "identificationLink", "url": {} }), "url"),
        (
            json!({ "scheme": "did", "did": ["did:web:a.example"] }),
            "did",
        ),
    ] {
        let input = json!({ "productIdentifier": identifier });
        let refusal = Validator::new(&input)
            .require_product_identifier("productIdentifier")
            .finish();
        let Err(PluginError::ValidationErrors(errors)) = refusal else {
            panic!("{member} of the wrong type was accepted");
        };
        assert_eq!(errors[0].field, format!("/productIdentifier/{member}"));
        assert_eq!(errors[0].code, "type", "{member}");
    }
}

#[test]
fn a_whole_number_below_one_is_out_of_range_and_a_fraction_is_not_a_whole_number() {
    for (value, code) in [
        (json!(0), "out_of_range"),
        (json!(-3), "out_of_range"),
        (json!(1.5), "type"),
    ] {
        let input = json!({ "x": value });
        assert_eq!(
            codes(input.clone(), |v| _ = v.require_positive_int("x")),
            [code]
        );
        assert_eq!(codes(input, |v| _ = v.optional_positive_int("x")), [code]);
    }
}

#[test]
fn readers_extract_values() {
    let input = json!({ "n": 3.5, "s": "hi", "bad": "x" });
    assert_eq!(num(&input, "n"), Some(3.5));
    assert_eq!(num(&input, "bad"), None);
    assert_eq!(str_of(&input, "s"), Some("hi"));
}
