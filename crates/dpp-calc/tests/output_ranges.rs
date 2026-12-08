//! Successful calculator outputs remain finite and within their declared ranges.

use chrono::NaiveDate;
use dpp_calc::clock::AssessmentClock;
use dpp_calc::co2e::{self, Co2eInputs, CradleToGateRuleset, MaterialFootprint};
use dpp_calc::recycled_content::{self, Art8Phase2Ruleset, RecycledContentInputs};
use dpp_calc::repairability::parameters::RepairabilityInputs;
use dpp_calc::repairability::{self, SimplifiedRepairabilityHeuristic};
use proptest::prelude::*;

fn nonnegative() -> impl Strategy<Value = f64> {
    prop_oneof![
        Just(-0.0),
        Just(0.0),
        Just(f64::from_bits(1)),
        Just(f64::MIN_POSITIVE),
        Just(f64::MAX),
        0.0f64..=100.0,
    ]
}

fn clock() -> AssessmentClock {
    AssessmentClock::placed_on(NaiveDate::from_ymd_opt(2036, 8, 18).expect("valid date"))
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 256,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn co2e_outputs_are_finite_for_successful_nonnegative_inputs(
        materials in prop::collection::vec((nonnegative(), nonnegative()), 0..5),
        energy_kwh in nonnegative(),
        grid_factor in nonnegative(),
    ) {
        let inputs = Co2eInputs {
            materials: materials
                .into_iter()
                .map(|(mass_kg, emission_factor_kg_co2e_per_kg)| MaterialFootprint {
                    mass_kg,
                    emission_factor_kg_co2e_per_kg,
                })
                .collect(),
            energy_kwh,
            grid_factor_kg_co2e_per_kwh: grid_factor,
        };
        if let Ok(result) = co2e::calculate(&inputs, &CradleToGateRuleset, clock()) {
            prop_assert!(result.material_co2e_kg.is_finite() && result.material_co2e_kg >= 0.0);
            prop_assert!(result.energy_co2e_kg.is_finite() && result.energy_co2e_kg >= 0.0);
            prop_assert!(result.total_co2e_kg.is_finite() && result.total_co2e_kg >= 0.0);
            for line in result.material_breakdown {
                prop_assert!(line.co2e_kg.is_finite() && line.co2e_kg >= 0.0);
            }
        }
    }

    #[test]
    fn repairability_outputs_are_finite_and_in_range(
        disassembly in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
        spare_parts in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
        repair_info in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
        diagnostic_tools in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
        software_updatability in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
        customer_support in prop_oneof![3 => 0u8..=2, 1 => 3u8..=u8::MAX],
    ) {
        let inputs = RepairabilityInputs {
            disassembly,
            spare_parts,
            repair_info,
            diagnostic_tools,
            software_updatability,
            customer_support,
        };
        if let Ok(result) = repairability::calculate(
            &inputs,
            &SimplifiedRepairabilityHeuristic,
            clock(),
        ) {
            prop_assert!(result.numeric_score.is_finite());
            prop_assert!((0.0..=10.0).contains(&result.numeric_score));
            for contribution in [
                result.contributions.disassembly,
                result.contributions.spare_parts,
                result.contributions.repair_info,
                result.contributions.diagnostic_tools,
                result.contributions.software_updatability,
                result.contributions.customer_support,
            ] {
                prop_assert!(contribution.is_finite() && (0.0..=10.0).contains(&contribution));
            }
        }
    }

    #[test]
    fn recycled_content_shortfalls_remain_percentages(
        cobalt_pct in prop::option::of(nonnegative()),
        lithium_pct in prop::option::of(nonnegative()),
        nickel_pct in prop::option::of(nonnegative()),
        lead_pct in prop::option::of(nonnegative()),
    ) {
        let inputs = RecycledContentInputs {
            cobalt_pct,
            lithium_pct,
            nickel_pct,
            lead_pct,
        };
        if let Ok(result) = recycled_content::calculate(&inputs, &Art8Phase2Ruleset, clock()) {
            for shortfall in result.shortfalls {
                prop_assert!(shortfall.declared_pct.is_finite());
                prop_assert!((0.0..=100.0).contains(&shortfall.declared_pct));
                prop_assert!(shortfall.required_pct.is_finite());
                prop_assert!((0.0..=100.0).contains(&shortfall.required_pct));
            }
        }
    }
}
