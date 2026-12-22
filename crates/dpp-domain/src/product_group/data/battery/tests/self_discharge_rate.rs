//! A self-discharge rate carries its unit.

use serde_json::json;

use super::super::*;

#[test]
fn a_rate_is_written_with_the_unit_it_was_stated_in() {
    let rate = SelfDischargeRate::new(1.2, SelfDischargeUnit::PercentPerMonth);
    let wire = serde_json::to_value(rate).expect("writes");
    assert_eq!(wire, json!({ "value": 1.2, "unit": "percentPerMonth" }));
    let yearly: SelfDischargeRate =
        serde_json::from_value(json!({ "value": 14.0, "unit": "percentPerYear" })).expect("reads");
    assert_eq!(yearly.unit, SelfDischargeUnit::PercentPerYear);
    // The unit is required, as a rate with none states nothing.
    assert!(serde_json::from_value::<SelfDischargeRate>(json!({ "value": 14.0 })).is_err());
}
