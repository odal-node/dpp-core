//! Tests of the `textile` module.

use super::super::*;

fn base_input() -> TextileLintInput<'static> {
    TextileLintInput {
        durability_score: Some(5.0),
        expected_wash_cycles: Some(50),
        repair_count: None,
        repair_history_url: None,
        prior_use_cycles: None,
        reuse_condition: None,
        repair_score: Some(5.0),
        disassembly_instructions: None,
        spare_parts_available: None,
        microplastic_shedding_mg_per_wash: None,
        fibres: &["cotton", "polyester"],
    }
}

// ── durability_wash_cycles_mismatch ─────────────────────────────────────

#[test]
fn durability_wash_cycles_consistent_passes() {
    assert!(durability_wash_cycles_mismatch(&base_input()).is_none());
}

#[test]
fn high_durability_low_cycles_triggers() {
    let mut input = base_input();
    input.durability_score = Some(9.0);
    input.expected_wash_cycles = Some(5);
    let finding = durability_wash_cycles_mismatch(&input).unwrap();
    assert_eq!(finding.code, "textile.durability_wash_cycles_mismatch");
}

// ── repair_count_without_history ────────────────────────────────────────

#[test]
fn no_repairs_passes() {
    assert!(repair_count_without_history(&base_input()).is_none());
}

#[test]
fn repairs_without_url_triggers() {
    let mut input = base_input();
    input.repair_count = Some(3);
    let finding = repair_count_without_history(&input).unwrap();
    assert_eq!(finding.code, "textile.repair_count_without_history");
}

#[test]
fn repairs_with_url_passes() {
    let mut input = base_input();
    input.repair_count = Some(3);
    input.repair_history_url = Some("https://example.com/repairs/123");
    assert!(repair_count_without_history(&input).is_none());
}

// ── prior_use_without_reuse_condition ───────────────────────────────────

#[test]
fn new_item_passes() {
    assert!(prior_use_without_reuse_condition(&base_input()).is_none());
}

#[test]
fn prior_use_without_condition_triggers() {
    let mut input = base_input();
    input.prior_use_cycles = Some(2);
    let finding = prior_use_without_reuse_condition(&input).unwrap();
    assert_eq!(finding.code, "textile.prior_use_without_reuse_condition");
}

// ── repair_score_high_without_support ───────────────────────────────────

#[test]
fn moderate_repair_score_passes() {
    assert!(repair_score_high_without_support(&base_input()).is_none());
}

#[test]
fn high_repair_score_without_support_triggers() {
    let mut input = base_input();
    input.repair_score = Some(9.0);
    let finding = repair_score_high_without_support(&input).unwrap();
    assert_eq!(finding.code, "textile.repair_score_high_without_support");
}

#[test]
fn high_repair_score_with_spare_parts_passes() {
    let mut input = base_input();
    input.repair_score = Some(9.0);
    input.spare_parts_available = Some(true);
    assert!(repair_score_high_without_support(&input).is_none());
}

// ── microplastic_shedding_without_synthetic_fibre ───────────────────────

#[test]
fn shedding_with_synthetic_fibre_passes() {
    let mut input = base_input();
    input.microplastic_shedding_mg_per_wash = Some(12.0); // fibres include polyester
    assert!(microplastic_shedding_without_synthetic_fibre(&input).is_none());
}

#[test]
fn shedding_with_only_natural_fibres_triggers() {
    let mut input = base_input();
    input.fibres = &["cotton", "wool"];
    input.microplastic_shedding_mg_per_wash = Some(12.0);
    let finding = microplastic_shedding_without_synthetic_fibre(&input).unwrap();
    assert_eq!(
        finding.code,
        "textile.microplastic_shedding_without_synthetic_fibre"
    );
}

#[test]
fn no_shedding_declared_passes() {
    let mut input = base_input();
    input.fibres = &["cotton"];
    assert!(microplastic_shedding_without_synthetic_fibre(&input).is_none());
}

// ── lint_textile aggregator ─────────────────────────────────────────────

#[test]
fn clean_input_produces_no_findings() {
    assert!(lint_textile(&base_input()).is_empty());
}

/// Every lint is in the pack: a textile that trips each of them gets each finding.
#[test]
fn a_textile_that_trips_every_lint_gets_every_finding() {
    let input = TextileLintInput {
        durability_score: Some(8.0),
        expected_wash_cycles: Some(9),
        repair_count: Some(1),
        prior_use_cycles: Some(1),
        repair_score: Some(8.0),
        microplastic_shedding_mg_per_wash: Some(0.1),
        fibres: &["cotton"],
        ..base_input()
    };
    let findings: alloc::vec::Vec<_> = lint_textile(&input).iter().map(|f| f.code).collect();
    assert_eq!(
        findings,
        [
            "textile.durability_wash_cycles_mismatch",
            "textile.repair_count_without_history",
            "textile.prior_use_without_reuse_condition",
            "textile.repair_score_high_without_support",
            "textile.microplastic_shedding_without_synthetic_fibre",
        ]
    );
}

/// Either half alone is no contradiction: durable and washed often, or neither.
#[test]
fn only_high_durability_with_few_washes_is_a_contradiction() {
    for (durability, cycles, flagged) in [
        (8.0, 9, true),
        (8.0, 10, false),
        (7.9, 9, false),
        (9.0, 50, false),
    ] {
        let mut input = base_input();
        input.durability_score = Some(durability);
        input.expected_wash_cycles = Some(cycles);
        assert_eq!(
            durability_wash_cycles_mismatch(&input).is_some(),
            flagged,
            "{durability} and {cycles}"
        );
    }
}

/// An item with no prior use has no condition to state, and one that states it is complete.
#[test]
fn a_reuse_condition_is_asked_for_only_after_prior_use() {
    for (cycles, condition, flagged) in [
        (0, None, false),
        (3, Some("good"), false),
        (0, Some("good"), false),
        (3, None, true),
    ] {
        let mut input = base_input();
        input.prior_use_cycles = Some(cycles);
        input.reuse_condition = condition;
        assert_eq!(
            prior_use_without_reuse_condition(&input).is_some(),
            flagged,
            "{cycles} and {condition:?}"
        );
    }
}

#[test]
fn a_shedding_figure_that_is_no_amount_is_not_judged() {
    for figure in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let mut input = base_input();
        input.fibres = &["cotton"];
        input.microplastic_shedding_mg_per_wash = Some(figure);
        assert!(
            microplastic_shedding_without_synthetic_fibre(&input).is_none(),
            "{figure}"
        );
    }
}
