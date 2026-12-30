//! The walk that finds numbers JSON cannot state.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::field_error::{FieldError, numbers, refuse_non_finite};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Everything {
    plain: f64,
    single: f32,
    stated: Option<f64>,
    absent: Option<f64>,
    in_a_list: Vec<Option<f64>>,
    by_name: BTreeMap<String, f64>,
    by_number: BTreeMap<u8, f64>,
    pair: (f64, u8),
    wrapped: Wrapped,
    #[serde(flatten)]
    flattened: Inner,
    variants: Vec<Variant>,
    whole: u64,
    text: &'static str,
}

#[derive(Serialize)]
struct Wrapped(f64);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Inner {
    deep: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Variant {
    Unit,
    Of(f64),
    Two(f64, f64),
    Named { figure: f64 },
}

fn everything(number: f64) -> Everything {
    Everything {
        plain: number,
        single: number as f32,
        stated: Some(number),
        absent: None,
        in_a_list: vec![Some(number), None, Some(number)],
        by_name: BTreeMap::from([("a/b~c".to_owned(), number)]),
        by_number: BTreeMap::from([(7, number)]),
        pair: (number, 1),
        wrapped: Wrapped(number),
        flattened: Inner { deep: number },
        variants: vec![
            Variant::Unit,
            Variant::Of(number),
            Variant::Two(number, number),
            Variant::Named { figure: number },
        ],
        whole: 3,
        text: "1.5",
    }
}

/// The pointers are those of the JSON the same value is written as.
#[test]
fn every_number_is_found_where_json_has_it() {
    let json = serde_json::to_value(everything(1.5)).expect("serialises");
    let found = numbers(&everything(1.5), &|_| true);
    assert_eq!(found.len(), 14, "{found:?}");
    for pointer in &found {
        let there = json.pointer(pointer).unwrap_or_else(|| panic!("{pointer}"));
        assert_eq!(there.as_f64(), Some(1.5), "{pointer}");
    }
}

#[test]
fn only_a_number_json_cannot_state_is_refused() {
    let refused = |number| -> Vec<FieldError> {
        refuse_non_finite(|wanted| numbers(&everything(number), wanted)).collect()
    };
    assert!(refused(0.0).is_empty());
    assert!(refused(f64::from(f32::MAX)).is_empty());
    for number in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let errors = refused(number);
        assert_eq!(errors.len(), 14, "{number}");
        assert_eq!(errors[0].field, "/plain");
        assert!(errors.iter().any(|e| e.field == "/byName/a~1b~0c"));
    }
}
