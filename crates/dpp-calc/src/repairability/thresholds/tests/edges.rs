//! Where a bundle's numbers stop being acceptable, and what a filled ruleset keeps.

use super::super::*;
use super::filled::{accept, bundle_offering, even_weights, heuristic_slice, valid_inputs};
use crate::error::CalcError;
use crate::repairability::parameters::RepairabilityInputs;
use crate::ruleset::Ruleset;

/// Fill the heuristic with band thresholds `a` to `d`.
fn banded(a: f64, b: f64, c: f64, d: f64) -> Result<(), CalcError> {
    let bundle = bundle_offering(serde_json::json!({
        "rulesets": {
            "repairability-heuristic-v1": { "thresholds": { "a": a, "b": b, "c": c, "d": d } }
        }
    }));
    FilledRepairabilityRuleset::adopt(&SimplifiedRepairabilityHeuristic, &accept(&bundle))
        .map(|filled| assert!(filled.is_some(), "the bundle offers this ruleset"))
}

/// The scale runs from 0 to 10, and no two grades may begin at one score.
#[test]
fn band_thresholds_lie_on_the_scale_and_apart() {
    assert!(banded(10.0, 7.0, 5.5, 0.1).is_ok());
    for (a, b, c, d) in [
        // Off the scale, at one end only.
        (10.1, 7.0, 5.5, 4.0),
        (8.5, 7.0, 5.5, 0.0),
        // Two grades that begin at one score.
        (7.0, 7.0, 5.5, 4.0),
        (8.5, 5.5, 5.5, 4.0),
        (8.5, 7.0, 4.0, 4.0),
    ] {
        assert!(banded(a, b, c, d).is_err(), "{a}, {b}, {c}, {d}");
    }
}

/// A parameter a publisher leaves out of the score has a weight of nothing.
#[test]
fn a_weight_of_zero_is_a_share_like_any_other() {
    let bundle = bundle_offering(heuristic_slice(serde_json::json!({
        "disassembly": 0.5,
        "spareParts": 0.5,
        "repairInfo": 0.0,
        "diagnosticTools": 0.0,
        "softwareUpdatability": 0.0,
        "customerSupport": 0.0,
    })));
    let filled =
        FilledRepairabilityRuleset::adopt(&SimplifiedRepairabilityHeuristic, &accept(&bundle))
            .expect("the bundle offers this ruleset")
            .expect("and adopting it succeeds");
    assert_eq!(filled.weights().repair_info, 0.0);
}

/// The numbers come from the bundle, and what the method refuses stays refused.
#[test]
fn a_filled_ruleset_states_its_numbers_and_keeps_the_methods_checks() {
    let bundle = bundle_offering(heuristic_slice(even_weights()));
    let filled =
        FilledRepairabilityRuleset::adopt(&SimplifiedRepairabilityHeuristic, &accept(&bundle))
            .expect("the bundle offers this ruleset")
            .expect("and adopting it succeeds");

    let stated = filled.parameters();
    assert_eq!(stated.group("weights"), Some(&even_weights()));

    assert!(filled.validate_cross_fields(&valid_inputs()).is_ok());
    let parts_nobody_can_reach = RepairabilityInputs {
        disassembly: 0,
        ..valid_inputs()
    };
    assert!(matches!(
        filled.validate_cross_fields(&parts_nobody_can_reach),
        Err(CalcError::CrossFieldViolation(_))
    ));
}
