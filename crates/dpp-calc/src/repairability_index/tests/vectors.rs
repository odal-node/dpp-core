//! Worked examples and boundary regressions for the EU 2023/1669 index.

use super::super::*;
use crate::clock::AssessmentClock;
use crate::error::CalcError;
use crate::parameters::RulesetParameters;
use crate::repairability_index::parameters::PriorityPartScores;
use crate::ruleset::{Effectivity, RegulatoryBasis, Ruleset, RulesetId, RulesetVersion};
use chrono::NaiveDate;

fn clock() -> AssessmentClock {
    AssessmentClock::placed_on(NaiveDate::from_ymd_opt(2026, 3, 14).unwrap())
}

/// All nine non-folding parts at the same score.
fn flat(score: u8, folding: Option<u8>) -> PriorityPartScores {
    PriorityPartScores {
        battery: score,
        display_assembly: score,
        back_cover: score,
        front_camera: score,
        rear_camera: score,
        charging_port: score,
        mechanical_button: score,
        microphone: score,
        speaker: score,
        folding_mechanism: folding,
    }
}

fn uniform(score: u8, folding: Option<u8>) -> RepairabilityIndexInputs {
    RepairabilityIndexInputs {
        disassembly_depth: flat(score, folding),
        fasteners: flat(score, folding),
        tools: flat(score, folding),
        spare_parts: score,
        software_updates: score,
        repair_information: score,
    }
}

#[test]
fn part_weights_sum_to_one() {
    // Both Annex IV weight sets must total 1, or aggregation is silently scaled.
    let r = Eu2023_1669Ruleset;
    for foldable in [false, true] {
        let w = r.part_weights(foldable);
        let total = w.battery
            + w.display_assembly
            + w.back_cover
            + w.minor_part * 6.0
            + w.folding_mechanism.unwrap_or(0.0);
        assert!(
            (total - 1.0).abs() < 1e-9,
            "foldable={foldable} part weights sum to {total}, expected 1"
        );
    }
}

#[test]
fn parameter_weights_sum_to_one() {
    let w = Eu2023_1669Ruleset.weights();
    let total = w.disassembly_depth
        + w.fasteners
        + w.tools
        + w.spare_parts
        + w.software_updates
        + w.repair_information;
    assert!((total - 1.0).abs() < 1e-9, "weights sum to {total}");
}

#[test]
fn all_fives_is_the_maximum_index_and_class_a() {
    let r = calculate(&uniform(5, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((r.index - 5.0).abs() < 1e-9, "index was {}", r.index);
    assert_eq!(r.class, RepairabilityClass::A);
}

#[test]
fn all_ones_is_the_minimum_index_and_class_e() {
    let r = calculate(&uniform(1, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((r.index - 1.0).abs() < 1e-9, "index was {}", r.index);
    assert_eq!(r.class, RepairabilityClass::E);
}

#[test]
fn foldable_weight_set_also_spans_one_to_five() {
    let lo = calculate(&uniform(1, Some(1)), &Eu2023_1669Ruleset, clock()).unwrap();
    let hi = calculate(&uniform(5, Some(5)), &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((lo.index - 1.0).abs() < 1e-9);
    assert!((hi.index - 5.0).abs() < 1e-9);
    assert!(hi.foldable);
}

/// Scores whose index is 4,00: 1,00 + 0,75 + 0,60 + 0,75 + 0,45 + 0,45.
fn index_of_four() -> RepairabilityIndexInputs {
    RepairabilityIndexInputs {
        disassembly_depth: flat(4, None),
        fasteners: flat(5, None),
        tools: flat(4, None),
        spare_parts: 5,
        software_updates: 3,
        repair_information: 3,
    }
}

/// Annex II Table 4 boundaries, driven through the real calculator.
///
/// A uniform score `s` across every parameter yields an index of exactly `s`,
/// because both weight sets sum to 1. A score of 2 or 4 is not one every parameter
/// can have, so those two points are reached with a mix.
#[test]
fn class_boundaries_match_annex_ii_table_4() {
    // R = 4,00 is the exact lower edge of class A.
    let a = calculate(&index_of_four(), &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((a.index - 4.0).abs() < 1e-9);
    assert_eq!(a.class, RepairabilityClass::A, "R = 4,00 is class A");

    // R = 3,00 sits inside C (3,35 > R >= 2,55).
    let c = calculate(&uniform(3, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!(c.class, RepairabilityClass::C);

    // R = 2,00 sits inside D (2,55 > R >= 1,75).
    // 0,50 + 0,45 + 0,30 + 0,15 + 0,45 + 0,15 = 2,00.
    let mut d_inputs = uniform(2, None);
    d_inputs.fasteners = flat(3, None);
    d_inputs.spare_parts = 1;
    d_inputs.software_updates = 3;
    d_inputs.repair_information = 1;
    let d = calculate(&d_inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((d.index - 2.0).abs() < 1e-9, "index was {}", d.index);
    assert_eq!(d.class, RepairabilityClass::D);

    // R = 1,00 is the floor of E.
    let e = calculate(&uniform(1, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!(e.class, RepairabilityClass::E);

    // Class B needs a non-integer: parts at 3, product-level parameters at 5
    // gives 3,00 + 0,15 * 2 * 3 = 3,90.
    let mut b_inputs = uniform(3, None);
    b_inputs.spare_parts = 5;
    b_inputs.software_updates = 5;
    b_inputs.repair_information = 5;
    let b = calculate(&b_inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert!((b.index - 3.90).abs() < 1e-9, "index was {}", b.index);
    assert_eq!(b.class, RepairabilityClass::B);
}

/// Just below the edge is the class below, also where two decimals would show the edge.
#[test]
fn just_below_an_edge_drops_a_class() {
    // One microphone a step harder to reach with tools, 0,05 * 0,15 less.
    let mut inputs = index_of_four();
    inputs.tools.microphone = 3;
    let below = calculate(&inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!((below.index, below.class), (3.9925, RepairabilityClass::B));

    // 0,0075 more for the tools and 0,0125 less for the depth: 3,995.
    inputs.tools.microphone = 5;
    inputs.disassembly_depth.microphone = 3;
    let below = calculate(&inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!((below.index, below.class), (3.995, RepairabilityClass::B));
}

#[test]
fn score_outside_one_to_five_is_rejected() {
    let mut i = uniform(3, None);
    i.spare_parts = 0;
    assert!(matches!(
        calculate(&i, &Eu2023_1669Ruleset, clock()),
        Err(crate::error::CalcError::InvalidInput(_))
    ));

    let mut j = uniform(3, None);
    j.disassembly_depth.battery = 6;
    assert!(matches!(
        calculate(&j, &Eu2023_1669Ruleset, clock()),
        Err(crate::error::CalcError::InvalidInput(_))
    ));
}

#[test]
fn inconsistent_foldability_is_rejected() {
    // Foldability selects the weight set, so it cannot differ per parameter.
    let inputs = RepairabilityIndexInputs {
        disassembly_depth: flat(3, Some(3)),
        fasteners: flat(3, None),
        tools: flat(3, Some(3)),
        spare_parts: 3,
        software_updates: 3,
        repair_information: 3,
    };
    assert!(matches!(
        calculate(&inputs, &Eu2023_1669Ruleset, clock()),
        Err(crate::error::CalcError::CrossFieldViolation(_))
    ));
}

#[test]
fn disassembly_depth_dominates_the_other_parameters() {
    // SDD carries 0,25 against 0,15 each — dropping it must cost more than
    // dropping any single other parameter.
    let mut drop_sdd = uniform(5, None);
    drop_sdd.disassembly_depth = flat(1, None);
    let mut drop_tools = uniform(5, None);
    drop_tools.tools = flat(1, None);

    let a = calculate(&drop_sdd, &Eu2023_1669Ruleset, clock())
        .unwrap()
        .index;
    let b = calculate(&drop_tools, &Eu2023_1669Ruleset, clock())
        .unwrap()
        .index;
    assert!(a < b, "SDD ({a}) should cost more than tools ({b})");
}

#[test]
fn ruleset_is_effective_from_the_regulation_date() {
    let r = Eu2023_1669Ruleset;
    assert_eq!(
        *r.effectivity(),
        crate::ruleset::Effectivity::open(chrono::NaiveDate::from_ymd_opt(2025, 6, 20).unwrap())
    );
    assert!(!r.regulatory_basis().regulation.is_empty());
}

#[test]
fn index_and_heuristic_use_different_scales() {
    // Guard against the two ever being conflated: this index tops out at 5,
    // the heuristic at 10. A caller mixing them would silently misreport.
    let idx = calculate(&uniform(5, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert!(idx.index <= 5.0);
    assert_ne!(
        Eu2023_1669Ruleset.id().0,
        crate::repairability::SimplifiedRepairabilityHeuristic
            .id()
            .0
    );
}

#[test]
fn the_class_is_that_of_the_exact_index() {
    let parts = |battery, display_assembly, back_cover, minor| PriorityPartScores {
        battery,
        display_assembly,
        back_cover,
        ..flat(minor, None)
    };
    // SDD 1,00, SF 1,80, ST 4,50: by hand 0,25 + 0,27 + 0,675 + 0,75 + 0,45 + 0,15 = 2,545,
    // which is below 2,55 and so class D, whatever two decimals would show.
    let mut inputs = RepairabilityIndexInputs {
        disassembly_depth: flat(1, None),
        fasteners: parts(3, 1, 3, 1),
        tools: parts(5, 5, 3, 4),
        spare_parts: 5,
        software_updates: 3,
        repair_information: 1,
    };
    let below = calculate(&inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!((below.fasteners, below.tools), (1.8, 4.5));
    assert_eq!(below.index, 2.545);
    assert_eq!(below.class, RepairabilityClass::D);

    // On the boundary itself: SDD 1,20, SF 1,60, ST 4,40, and so 0,30 + 0,24 + 0,66 + 0,75 +
    // 0,45 + 0,15 = 2,55, which is class C.
    inputs.disassembly_depth = parts(1, 1, 3, 1);
    inputs.fasteners = parts(1, 1, 1, 3);
    inputs.tools = parts(5, 5, 2, 4);
    let on = calculate(&inputs, &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!(
        (on.disassembly_depth, on.fasteners, on.tools),
        (1.2, 1.6, 4.4)
    );
    assert_eq!(on.index, 2.55);
    assert_eq!(on.class, RepairabilityClass::C);
}

/// The enacted ruleset with weights of somebody else's.
struct Reweighted(IndexWeights);

impl Ruleset for Reweighted {
    fn id(&self) -> &RulesetId {
        Eu2023_1669Ruleset.id()
    }
    fn version(&self) -> &RulesetVersion {
        Eu2023_1669Ruleset.version()
    }
    fn effectivity(&self) -> &Effectivity {
        Eu2023_1669Ruleset.effectivity()
    }
    fn regulatory_basis(&self) -> &RegulatoryBasis {
        Eu2023_1669Ruleset.regulatory_basis()
    }
    fn parameters(&self) -> RulesetParameters {
        Eu2023_1669Ruleset.parameters()
    }
}

impl RepairabilityIndexRuleset for Reweighted {
    fn weights(&self) -> &IndexWeights {
        &self.0
    }
    fn part_weights(&self, foldable: bool) -> &PartWeights {
        Eu2023_1669Ruleset.part_weights(foldable)
    }
    fn class_boundaries(&self) -> &IndexClassBoundaries {
        Eu2023_1669Ruleset.class_boundaries()
    }
}

/// 0,245 and 0,155 would count as 0,25 and 0,16, and the weights as 1,01 together.
#[test]
fn a_weight_the_sum_cannot_hold_is_refused_and_not_rounded() {
    let enacted = Eu2023_1669Ruleset.weights();
    let finer = Reweighted(IndexWeights {
        disassembly_depth: 0.245,
        fasteners: 0.155,
        ..*enacted
    });
    for weights in [
        finer,
        Reweighted(IndexWeights {
            tools: f64::NAN,
            ..*enacted
        }),
    ] {
        assert!(matches!(
            calculate(&uniform(1, None), &weights, clock()),
            Err(CalcError::InvalidInput(_))
        ));
    }
    let same = Reweighted(IndexWeights { ..*enacted });
    assert_eq!(
        calculate(&uniform(1, None), &same, clock()).unwrap().index,
        1.0
    );
}

/// Every index the scores can give is at a boundary's exact side. The reference is the
/// formula in whole numbers written out once more, over every aggregate a rigid product
/// can have for one parameter and a range of the others.
#[test]
fn no_index_falls_on_the_wrong_side_of_a_boundary() {
    let mut on_a_boundary = 0;
    for tool in 1..=5u8 {
        for minor in 1..=5u8 {
            for spare in 1..=5u8 {
                for update in [1, 3, 5] {
                    for fastener in [1, 3, 5] {
                        let inputs = RepairabilityIndexInputs {
                            disassembly_depth: flat(minor, None),
                            fasteners: flat(fastener, None),
                            tools: PriorityPartScores {
                                battery: tool,
                                speaker: minor,
                                ..flat(3, None)
                            },
                            spare_parts: spare,
                            software_updates: update,
                            repair_information: 3,
                        };
                        let st = 30 * u32::from(tool) + 5 * u32::from(minor) + 3 * 65;
                        let r = 25 * 100 * u32::from(minor)
                            + 15 * 100 * u32::from(fastener)
                            + 15 * st
                            + 15 * 100 * (u32::from(spare) + u32::from(update) + 3);
                        let class = match r {
                            40_000.. => RepairabilityClass::A,
                            33_500.. => RepairabilityClass::B,
                            25_500.. => RepairabilityClass::C,
                            17_500.. => RepairabilityClass::D,
                            _ => RepairabilityClass::E,
                        };
                        on_a_boundary += usize::from([40_000, 33_500, 25_500, 17_500].contains(&r));
                        let result = calculate(&inputs, &Eu2023_1669Ruleset, clock()).unwrap();
                        assert_eq!(result.class, class, "R = {r} ten-thousandths");
                        assert_eq!((result.index * 10_000.0).round() as u32, r);
                    }
                }
            }
        }
    }
    assert!(on_a_boundary > 0, "no case sits on a boundary");
}

/// Annex IV point 5 scores these three in steps of 5, 3 and 1.
#[test]
fn a_score_the_annex_does_not_give_is_refused() {
    for score in [2, 4] {
        let cases: [fn(&mut RepairabilityIndexInputs, u8); 4] = [
            |i, s| i.fasteners.speaker = s,
            |i, s| i.fasteners.battery = s,
            |i, s| i.software_updates = s,
            |i, s| i.repair_information = s,
        ];
        for change in cases {
            let mut inputs = uniform(3, None);
            change(&mut inputs, score);
            assert!(matches!(
                calculate(&inputs, &Eu2023_1669Ruleset, clock()),
                Err(CalcError::InvalidInput(_))
            ));
        }
        let mut inputs = uniform(3, None);
        inputs.tools = flat(score, None);
        inputs.disassembly_depth = flat(score, None);
        inputs.spare_parts = score;
        assert!(calculate(&inputs, &Eu2023_1669Ruleset, clock()).is_ok());
    }
}

/// The result says which rule produced it, and the rule is not applied to a date it did
/// not yet govern.
#[test]
fn the_index_carries_a_receipt_and_starts_with_the_regulation() {
    let result = calculate(&uniform(3, None), &Eu2023_1669Ruleset, clock()).unwrap();
    assert_eq!(
        result.receipt.ruleset_id,
        "eu-2023-1669-repairability-index"
    );
    assert_eq!(result.receipt.output_hash.len(), 64);

    let day_before = NaiveDate::from_ymd_opt(2025, 6, 19).unwrap();
    let early = calculate(
        &uniform(3, None),
        &Eu2023_1669Ruleset,
        AssessmentClock::placed_on(day_before),
    );
    assert!(early.is_err());
}
