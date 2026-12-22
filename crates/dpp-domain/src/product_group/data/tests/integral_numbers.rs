//! Unit tests for recursive integral-number normalization.

use crate::product_group::data::product_group_data::{ProductGroupData, integral_numbers};
use serde_json::Value;

#[test]
fn normalizes_integral_floats_recursively_only_inside_the_exact_range() {
    let mut value: Value = serde_json::from_str(
        r#"{"nested":[{"numbers":[7,7.0,7e0,7.5,-7.0,-0.0,1e300,9007199254740991.0,9007199254740992.0,9007199254740994.0]}]}"#,
    )
    .expect("valid JSON numbers");

    integral_numbers(&mut value);

    let numbers = &value["nested"][0]["numbers"];
    assert_eq!(numbers[0].as_u64(), Some(7));
    assert_eq!(numbers[1].as_u64(), Some(7));
    assert_eq!(numbers[2].as_u64(), Some(7));
    assert!(!numbers[1].is_f64());
    assert!(!numbers[2].is_f64());
    assert!(numbers[3].is_f64());
    assert_eq!(numbers[3].as_f64(), Some(7.5));
    assert_eq!(numbers[4].as_i64(), Some(-7));
    assert_eq!(numbers[5].as_u64(), Some(0));
    assert!(!numbers[5].is_f64());
    assert!(numbers[6].is_f64());
    assert_eq!(numbers[7].as_u64(), Some(9_007_199_254_740_991));
    assert!(!numbers[7].is_f64());
    assert!(numbers[8].is_f64());
    assert!(numbers[9].is_f64());
}

#[test]
fn other_product_group_payload_keeps_its_number_representation() {
    let input: Value =
        serde_json::from_str(r#"{"productGroup":"photovoltaic","unmodelledCount":7.0}"#)
            .expect("valid JSON object");
    let data: ProductGroupData =
        serde_json::from_value(input).expect("an unmodelled product group is retained");
    let output = serde_json::to_value(data).expect("serialises");

    assert!(output["unmodelledCount"].is_f64());
    assert_eq!(output["unmodelledCount"].as_f64(), Some(7.0));
}
