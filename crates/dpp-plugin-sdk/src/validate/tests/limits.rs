//! Each check at its limits: the last value it accepts and the first it refuses.

use super::super::*;
use dpp_plugin_traits::PluginError;
use serde_json::{Value, json};

type Check = for<'a, 'b> fn(&'a mut Validator<'b>) -> &'a mut Validator<'b>;

/// The code `check` refuses `value` with, or `None` when it accepts it.
fn code(value: &Value, check: Check) -> Option<String> {
    let input = json!({ "f": value });
    let mut validator = Validator::new(&input);
    check(&mut validator);
    match validator.finish() {
        Ok(()) => None,
        Err(PluginError::ValidationErrors(errors)) => {
            assert_eq!(errors.len(), 1, "{value}: {errors:?}");
            assert_eq!(errors[0].field, "/f");
            Some(errors[0].code.clone())
        }
        Err(other) => panic!("{value}: {other:?}"),
    }
}

/// Assert that `check` accepts every one of `accepted` and refuses every one of
/// `refused` with the code beside it.
fn holds(name: &str, check: Check, accepted: &[Value], refused: &[(Value, &str)]) {
    for value in accepted {
        assert_eq!(code(value, check), None, "{name} refused {value}");
    }
    for (value, expected) in refused {
        let given = code(value, check);
        assert_eq!(given.as_deref(), Some(*expected), "{name} on {value}");
    }
}

#[test]
fn text_is_held_to_its_limits() {
    holds(
        "require_str",
        |v| v.require_str("f"),
        &[json!("a"), json!(" a ")],
        &[(json!(""), "empty"), (json!(" \t"), "empty")],
    );
    holds(
        "require_enum",
        |v| v.require_enum("f", &["A", "B"]),
        &[json!("A"), json!("B")],
        &[(json!("a"), "out_of_range"), (json!(""), "out_of_range")],
    );
    // `format` is a value that is no country code at all, `invalid` one that names
    // no country.
    holds(
        "require_country",
        |v| v.require_country("f"),
        &[json!("DE"), json!("FR")],
        &[
            (json!("de"), "format"),
            (json!("DEU"), "format"),
            (json!("D"), "format"),
            (json!("XX"), "invalid"),
        ],
    );
}

#[test]
fn a_number_is_held_to_its_limits() {
    holds(
        "require_positive",
        |v| v.require_positive("f"),
        &[json!(0.001), json!(7)],
        &[(json!(0), "out_of_range"), (json!(-0.001), "out_of_range")],
    );
    holds(
        "require_non_negative",
        |v| v.require_non_negative("f"),
        &[json!(0), json!(0.001)],
        &[(json!(-0.001), "out_of_range")],
    );
    holds(
        "optional_non_negative",
        |v| v.optional_non_negative("f"),
        &[Value::Null, json!(0), json!(0.001)],
        &[(json!(-0.001), "out_of_range")],
    );
    let outside = [
        (json!(-0.001), "out_of_range"),
        (json!(100.001), "out_of_range"),
    ];
    holds(
        "require_pct",
        |v| v.require_pct("f"),
        &[json!(0), json!(50.5), json!(100)],
        &outside,
    );
    holds(
        "optional_pct",
        |v| v.optional_pct("f"),
        &[Value::Null, json!(0), json!(50.5), json!(100)],
        &outside,
    );
    holds(
        "optional_range",
        |v| v.optional_range("f", 0.0, 100.0),
        &[Value::Null, json!(0), json!(50.5), json!(100)],
        &outside,
    );
}

#[test]
fn a_list_or_an_object_has_to_hold_something() {
    holds(
        "require_non_empty_array",
        |v| v.require_non_empty_array("f"),
        &[json!([0])],
        &[(json!([]), "empty")],
    );
    holds(
        "require_object",
        |v| v.require_object("f"),
        &[json!({ "a": null })],
        &[(json!({}), "empty")],
    );
}

/// A failure inside the object names the member, and one of the object names the object.
#[test]
fn a_number_inside_an_object_is_held_to_its_limits() {
    let refusal = |value: Value| {
        let input = json!({ "f": value });
        match Validator::new(&input)
            .optional_object_range("f", "n", 0.0, 10.0)
            .finish()
        {
            Ok(()) => None,
            Err(PluginError::ValidationErrors(mut errors)) => {
                assert_eq!(errors.len(), 1, "{input}: {errors:?}");
                let error = errors.remove(0);
                Some((error.field, error.code))
            }
            Err(other) => panic!("{input}: {other:?}"),
        }
    };
    for accepted in [Value::Null, json!({ "n": 0 }), json!({ "n": 10, "m": "x" })] {
        assert_eq!(refusal(accepted.clone()), None, "{accepted}");
    }
    for (value, field, code) in [
        (json!(7.5), "/f", "type"),
        (json!({}), "/f/n", "missing"),
        (json!({ "n": null }), "/f/n", "missing"),
        (json!({ "n": "7" }), "/f/n", "type"),
        (json!({ "n": -0.001 }), "/f/n", "out_of_range"),
        (json!({ "n": 10.001 }), "/f/n", "out_of_range"),
    ] {
        let expected = Some((field.to_owned(), code.to_owned()));
        assert_eq!(refusal(value.clone()), expected, "{value}");
    }
}
