//! The fully populated sample of `battery`.

use serde_json::json;

use super::shared::{at, critical_raw_material, gs1_identifier, on};
use crate::product_group::*;
use crate::test_support::{
    sample_carbon_footprint_declaration, sample_document, sample_documents,
    sample_due_diligence_assurances, sample_state_of_charge_histogram,
    sample_temperature_histogram, sample_text, sample_waste_battery_management,
};

pub(in crate::product_group::tests) fn battery() -> ProductGroupData {
    ProductGroupData::Battery(Box::new(current()))
}

fn current() -> BatteryData {
    BatteryData {
        product_identifier: gs1_identifier(),
        battery_chemistry: BatteryChemistries::new(vec![BatteryChemistry::Nmc])
            .expect("one chemistry"),
        nominal_voltage_v: 3.2,
        nominal_capacity_ah: 100.0,
        expected_lifetime_cycles: Some(3000),
        co2e_per_unit_kg: Some(85.4),
        recycled_content_cobalt_pct: Some(12.0),
        recycled_content_lithium_pct: Some(6.0),
        recycled_content_nickel_pct: Some(9.0),
        state_of_health_pct: None,
        rated_capacity_kwh: Some(0.32),
        carbon_footprint_class: Some(CarbonFootprintClass::new("B").expect("valid label")),
        carbon_footprint_class_ruleset_id: Some("test-ruleset".into()),
        carbon_footprint_class_ruleset_version: Some("0.0.0-test".into()),
        due_diligence_url: Some("https://example.com/due-diligence".into()),
        cathode_material: Some(vec![MaterialComposition {
            name: "lithium nickel manganese cobalt oxide".into(),
            weight_pct: 35.0,
            cas_number: Some("346417-97-8".into()),
        }]),
        anode_material: Some(vec![MaterialComposition {
            name: "graphite".into(),
            weight_pct: 20.0,
            cas_number: Some("7782-42-5".into()),
        }]),
        electrolyte_material: Some(vec![MaterialComposition {
            name: "lithium hexafluorophosphate".into(),
            weight_pct: 8.0,
            cas_number: Some("21324-40-3".into()),
        }]),
        critical_raw_materials: Some(vec![critical_raw_material()]),
        disassembly_instructions_url: None,
        soh_methodology: Some("IEC 62660-1:2018".into()),
        operating_temp_min_c: Some(-20.0),
        operating_temp_max_c: Some(60.0),
        rated_energy_wh: Some(320.0),
        recycled_content_lead_pct: Some(0.0),
        battery_weight_kg: Some(15.5),
        battery_type: BatteryType::Ev,
        initial_round_trip_efficiency_pct: Some(96.0),
        round_trip_efficiency_at_half_cycle_life_pct: Some(94.5),
        round_trip_efficiency_pct: None,
        internal_resistance_mohm: None,
        internal_cell_resistance_mohm: Some(0.8),
        internal_pack_resistance_mohm: Some(2.4),
        placed_on_market_date: Some(on()),
        manufacturing_date: Some(at()),
        manufacturing_place: Some("DE:Munich".into()),
        battery_model_id: Some("EX-4680-LFP".into()),
        battery_passport_number: None,
        expected_lifetime: Some(Box::new(ExpectedLifetime {
            put_into_service_date: Some(on()),
            energy_throughput_kwh: 1250.0,
            capacity_throughput_ah: 9000.0,
            harmful_events: HarmfulEvents {
                deep_discharge_events: Some(1),
                hours_in_extreme_temperature: Some(12.0),
                hours_charging_in_extreme_temperature: Some(2.0),
                hours_above_temperature_range: Some(8.0),
                hours_below_temperature_range: Some(4.0),
                hours_charging_above_temperature_range: Some(1.5),
                hours_charging_below_temperature_range: Some(0.5),
                overcharge_events: Some(2),
            },
            full_equivalent_cycles: 850.0,
        })),
        recycled_content_reporting_year: Some(2026),
        state_of_health: Some(Box::new(StateOfHealth::ElectricVehicle { soce_pct: 98.0 })),
        hazardous_substances: Some(vec![HazardousSubstance {
            name: "lead".into(),
            cas_number: Some("7439-92-1".into()),
            concentration_pct: Some(0.1),
        }]),
        usable_extinguishing_agent: None,
        renewable_content_pct: Some(10.0),
        minimal_voltage_v: Some(2.5),
        maximum_voltage_v: Some(3.65),
        voltage_temperature_range: None,
        original_power_capability_w: Some(4000.0),
        power_limit_min_w: Some(0.0),
        power_limit_max_w: Some(2000.0),
        power_temperature_range: Some(TemperatureRange {
            min_c: -20.0,
            max_c: 60.0,
        }),
        expected_lifetime_reference_test: None,
        capacity_threshold_for_exhaustion_pct: Some(80.0),
        not_in_use_temperature_range: Some(TemperatureRange {
            min_c: -10.0,
            max_c: 35.0,
        }),
        not_in_use_temperature_reference_test: None,
        commercial_warranty_period_months: Some(96),
        cycle_life_test_c_rate: Some(1.0),
        marking_information: None,
        hazard_symbol: None,
        eu_declaration_of_conformity: None,
        waste_battery_information: None,
        component_part_numbers: Some(vec!["CELL-42".into()]),
        spare_parts_contacts: Some("spares@example.com".into()),
        safety_measures: None,
        test_report_results: None,
        dynamic_performance: Some(Box::new(DynamicPerformance {
            rated_capacity_ah: Some(100.0),
            capacity_fade_pct: Some(5.0),
            power_w: Some(3200.0),
            power_fade_pct: Some(4.0),
            internal_resistance_mohm: Some(1.1),
            internal_resistance_increase_pct: Some(10.0),
            round_trip_efficiency_pct: Some(95.0),
            round_trip_efficiency_fade_pct: Some(1.0),
            expected_lifetime_cycles: Some(3000),
            expected_lifetime_years: Some(10.0),
            remaining_usable_energy_kwh: Some(61.5),
        })),
        battery_status: Some(BatteryStatus::Original.into()),
        usage_history: Some(Box::new(UsageHistory {
            charge_discharge_cycles: Some(120),
            charging_cycles: Some(125),
            discharging_cycles: Some(118),
            negative_events: None,
            negative_events_description: Some(sample_text("Overcurrent on 2026-05-03")),
            operating_conditions: Some(vec![EnvironmentalReading {
                recorded_at: at(),
                temperature_c: Some(22.0),
                note: Some("parked".into()),
            }]),
            state_of_charge: Some(vec![StateOfChargeReading {
                recorded_at: at(),
                state_of_charge_pct: 80.0,
            }]),
            temperature_histogram: Some(sample_temperature_histogram()),
            state_of_charge_histogram: Some(sample_state_of_charge_histogram()),
        })),
        due_diligence_operator_scope: Some(DueDiligenceOperatorScope::BelowTurnoverThreshold),
        eu_declaration_of_conformity_document: None,
        dismantling_information_document: Some(sample_documents("dismantling")),
        spare_parts_document: Some(sample_documents("spare-parts")),
        safety_measures_document: Some(sample_documents("safety-measures")),
        test_report_document: Some(sample_documents("test-report")),
        waste_battery_management: Some(sample_waste_battery_management()),
        chemical_symbols: Some(
            ChemicalSymbols::new(vec![HazardSymbol::Cadmium, HazardSymbol::Lead])
                .expect("two different symbols"),
        ),
        detailed_composition: Some(sample_text(
            "Cathode LiFePO4, anode graphite, electrolyte LiPF6",
        )),
        extinguishing_agent: Some(sample_text("Dry powder")),
        cycle_life_reference_test: Some(sample_text("IEC 62660-1:2018")),
        not_in_use_temperature_range_test: Some(sample_text("IEC 62620")),
        cycle_life_discharge_c_rate: Some(0.5),
        battery_product_number: Some("PN-4680-LFP".into()),
        battery_other_identification_element: Some("Series 4680, cell format B".into()),
        certified_usable_energy_kwh: Some(0.31),
        power_to_energy_ratio_w_per_wh: Some(2.5),
        initial_self_discharge_rate: Some(SelfDischargeRate::new(
            1.2,
            SelfDischargeUnit::PercentPerMonth,
        )),
        due_diligence_assurances: Some(sample_due_diligence_assurances()),
        carbon_footprint_declaration: Some(sample_carbon_footprint_declaration()),
        minimal_voltage_temperature_range: Some(TemperatureRange {
            min_c: -10.0,
            max_c: 40.0,
        }),
        nominal_voltage_temperature_range: Some(TemperatureRange {
            min_c: 0.0,
            max_c: 35.0,
        }),
        maximum_voltage_temperature_range: Some(TemperatureRange {
            min_c: 10.0,
            max_c: 45.0,
        }),
        separate_collection_symbol_applied: Some(true),
        eu_declarations_of_conformity: Some(sample_documents("declaration-of-conformity")),
    }
}

/// A battery as v2.12.0 has it: every key of that version filled, and the chemistry as one text
/// with that version's word for it.
pub(in crate::product_group::tests) fn battery_of_v2_12() -> BatteryData {
    let current = current();
    BatteryData {
        battery_chemistry: BatteryChemistries::from_earlier_text("NMC"),
        state_of_health_pct: Some(Some(100.0)),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        round_trip_efficiency_pct: Some(95.0),
        internal_resistance_mohm: Some(1.2),
        battery_passport_number: Some("00000000-0000-4000-8000-000000000001".into()),
        usable_extinguishing_agent: Some("dry powder".into()),
        voltage_temperature_range: Some(TemperatureRange {
            min_c: -10.0,
            max_c: 45.0,
        }),
        expected_lifetime_reference_test: Some("IEC 62660-1:2018".into()),
        not_in_use_temperature_reference_test: Some("IEC 62620".into()),
        marking_information: Some("Li-ion, see the label".into()),
        battery_status: Some(stored(json!("re-used"))),
        hazard_symbol: Some(stored(json!("lead"))),
        chemical_symbols: Some(stored(json!(["cadmium", "lead"]))),
        eu_declaration_of_conformity: Some("https://example.com/declaration".into()),
        waste_battery_information: Some("Return to a collection point".into()),
        safety_measures: Some("Fuse and thermal cut-off".into()),
        test_report_results: Some("pass".into()),
        usage_history: current.usage_history.clone().map(|mut usage| {
            usage.negative_events = Some(vec!["overcurrent".into()]);
            usage.temperature_histogram = Some(stored(json!({
                "rangeUnit": "celsius",
                "valueUnit": "hours",
                "bins": [{ "lowerBound": -20.0, "upperBound": 0.0, "value": 12.5 }]
            })));
            usage
        }),
        eu_declaration_of_conformity_document: Some(sample_document("declaration-of-conformity")),
        eu_declarations_of_conformity: None,
        ..current
    }
}

/// A value in the words a passport from before v3.0.0 has.
fn stored<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> T {
    serde_json::from_value(value).expect("an earlier word is read")
}
