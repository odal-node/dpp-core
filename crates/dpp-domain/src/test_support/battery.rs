//! A battery's data, and samples of what only a battery has.

use chrono::Utc;

use super::{sample_document, sample_text};
use crate::product_group::{BatteryChemistries, BatteryChemistry, BatteryData, BatteryType};

/// All ten waste-battery items, each stated in one language.
pub(crate) fn sample_waste_battery_management() -> crate::product_group::WasteBatteryManagement {
    let text = |item: &str| Some(sample_text(&format!("Text of {item}")));
    crate::product_group::WasteBatteryManagement {
        end_user_role_in_waste_prevention: text("waste prevention"),
        end_user_role_in_separate_collection: text("separate collection"),
        separate_collection_points: text("separate collection points"),
        take_back_collection_points: text("take-back points"),
        preparation_for_reuse_facilities: text("re-use facilities"),
        preparation_for_repurposing_facilities: text("repurposing facilities"),
        waste_battery_treatment_facilities: text("treatment facilities"),
        waste_battery_safety_instructions: text("safety instructions"),
        battery_label_symbol_meaning: text("label meaning"),
        battery_substances_impact: text("substances impact"),
    }
}

/// A temperature histogram of three bins, in degrees Celsius and hours.
pub(crate) fn sample_temperature_histogram() -> crate::product_group::TemperatureHistogram {
    use crate::product_group::{HistogramBin, HistogramValueUnit};
    crate::product_group::TemperatureHistogram::new(
        HistogramValueUnit::Hours,
        vec![
            HistogramBin::new(-20.0, 0.0, 12.5),
            HistogramBin::new(0.0, 25.0, 4100.0),
            HistogramBin::new(25.0, 60.0, 310.25),
        ],
    )
    .expect("a valid histogram")
}

/// A state-of-charge histogram of two bins, in percent and percent of the recorded time.
pub(crate) fn sample_state_of_charge_histogram() -> crate::product_group::StateOfChargeHistogram {
    use crate::product_group::{HistogramBin, HistogramValueUnit};
    crate::product_group::StateOfChargeHistogram::new(
        HistogramValueUnit::Percent,
        vec![
            HistogramBin::new(0.0, 50.0, 35.0),
            HistogramBin::new(50.0, 100.0, 65.0),
        ],
    )
    .expect("a valid histogram")
}

/// Two self-discharge rates, the later one first and in a different unit from the earlier.
pub(crate) fn sample_self_discharge_series() -> Vec<crate::product_group::SelfDischargeReading> {
    use chrono::TimeZone;

    use crate::product_group::{SelfDischargeReading, SelfDischargeUnit};
    vec![
        SelfDischargeReading::new(
            Utc.with_ymd_and_hms(2026, 9, 1, 8, 30, 0).unwrap(),
            10.5,
            SelfDischargeUnit::PercentPerYear,
        ),
        SelfDischargeReading::new(
            Utc.with_ymd_and_hms(2026, 3, 1, 8, 30, 0).unwrap(),
            0.75,
            SelfDischargeUnit::PercentPerMonth,
        ),
    ]
}

/// Two different third-party assurance documents.
pub(crate) fn sample_due_diligence_assurances() -> crate::document::DocumentList {
    crate::document::DocumentList::new(vec![
        sample_document("assurance-a"),
        sample_document("assurance-b"),
    ])
    .expect("two different references")
}

/// A carbon footprint declaration with every member stated, for the plant of GLN
/// 4012345000009.
pub(crate) fn sample_carbon_footprint_declaration()
-> crate::product_group::CarbonFootprintDeclaration {
    use chrono::NaiveDate;

    use crate::identifier::{ActorIdentifier, Gln, GlnAi};
    use crate::product_group::{
        CarbonFootprintByStage, CarbonFootprintClass, CarbonFootprintDeclaration,
        CarbonFootprintReview, CarbonFootprintReviewType,
    };
    CarbonFootprintDeclaration {
        carbon_footprint_kg_co2e_per_kwh: Some(52.4),
        life_cycle_stages_kg_co2e_per_kwh: Some(CarbonFootprintByStage {
            raw_material_acquisition_and_pre_processing: Some(30.1),
            main_product_production: Some(15.0),
            distribution: Some(2.3),
            end_of_life_and_recycling: Some(5.0),
        }),
        eu_declaration_of_conformity_number: Some("EU-DOC-2026-0042".into()),
        public_study_document: Some(sample_document("carbon-footprint-study")),
        review: Some(CarbonFootprintReview {
            review_type: Some(CarbonFootprintReviewType::AccreditedThirdPartyReview),
            review_date: NaiveDate::from_ymd_opt(2026, 11, 30),
            verifier_name: Some("Example Notified Body".into()),
            report_document: Some(sample_document("carbon-footprint-review")),
        }),
        background_database: Some("Example EF-compliant background database".into()),
        manufacturing_plant_identifier: Some(ActorIdentifier::gs1(
            GlnAi::Location,
            Gln::parse("4012345000009").expect("a valid GLN"),
        )),
        performance_class: Some(CarbonFootprintClass::new("B").expect("valid label")),
        performance_class_ruleset_id: Some("example-classes".into()),
        performance_class_ruleset_version: Some("0.0.0-test".into()),
    }
}

/// A minimal, valid `BatteryData` (LFP chemistry, a real check-digit-valid GTIN).
pub(crate) fn sample_battery_data() -> BatteryData {
    BatteryData {
        // 09506000134352 — verified valid GTIN-14, used throughout the test suite.
        product_identifier: crate::identifier::ProductIdentifier::gs1(
            crate::Gtin::parse("09506000134352").expect("valid GTIN literal"),
        ),
        battery_chemistry: BatteryChemistries::new(vec![BatteryChemistry::Lfp])
            .expect("one chemistry"),
        nominal_voltage_v: 3.2,
        nominal_capacity_ah: 100.0,
        expected_lifetime_cycles: Some(3000),
        co2e_per_unit_kg: Some(85.4),
        recycled_content_cobalt_pct: None,
        recycled_content_lithium_pct: None,
        recycled_content_nickel_pct: None,
        state_of_health_pct: None,
        state_of_health: None,
        expected_lifetime: None,
        hazardous_substances: None,
        usable_extinguishing_agent: None,
        renewable_content_pct: None,
        minimal_voltage_v: None,
        maximum_voltage_v: None,
        voltage_temperature_range: None,
        original_power_capability_w: None,
        power_limit_min_w: None,
        power_limit_max_w: None,
        power_temperature_range: None,
        expected_lifetime_reference_test: None,
        capacity_threshold_for_exhaustion_pct: None,
        not_in_use_temperature_range: None,
        not_in_use_temperature_reference_test: None,
        commercial_warranty_period_months: None,
        cycle_life_test_c_rate: None,
        marking_information: None,
        hazard_symbol: None,
        eu_declaration_of_conformity: None,
        waste_battery_information: None,
        component_part_numbers: None,
        spare_parts_contacts: None,
        safety_measures: None,
        test_report_results: None,
        dynamic_performance: None,
        battery_status: None,
        usage_history: None,
        due_diligence_operator_scope: None,
        eu_declaration_of_conformity_document: None,
        eu_declarations_of_conformity: None,
        dismantling_information_document: None,
        spare_parts_document: None,
        safety_measures_document: None,
        test_report_document: None,
        waste_battery_management: None,
        chemical_symbols: None,
        detailed_composition: None,
        extinguishing_agent: None,
        cycle_life_reference_test: None,
        not_in_use_temperature_range_test: None,
        cycle_life_discharge_c_rate: None,
        battery_product_number: None,
        battery_other_identification_element: None,
        certified_usable_energy_kwh: None,
        power_to_energy_ratio_w_per_wh: None,
        initial_self_discharge_rate: None,
        due_diligence_assurances: None,
        carbon_footprint_declaration: None,
        minimal_voltage_temperature_range: None,
        nominal_voltage_temperature_range: None,
        maximum_voltage_temperature_range: None,
        separate_collection_symbol_applied: None,
        recycled_content_reporting_year: None,
        rated_capacity_kwh: None,
        carbon_footprint_class: None,
        carbon_footprint_class_ruleset_id: None,
        carbon_footprint_class_ruleset_version: None,
        due_diligence_url: None,
        cathode_material: None,
        anode_material: None,
        electrolyte_material: None,
        critical_raw_materials: None,
        disassembly_instructions_url: None,
        soh_methodology: None,
        operating_temp_min_c: None,
        operating_temp_max_c: None,
        rated_energy_wh: None,
        recycled_content_lead_pct: None,
        battery_weight_kg: None,
        battery_type: BatteryType::Portable,
        initial_round_trip_efficiency_pct: None,
        round_trip_efficiency_at_half_cycle_life_pct: None,
        round_trip_efficiency_pct: None,
        internal_resistance_mohm: None,
        internal_cell_resistance_mohm: None,
        internal_pack_resistance_mohm: None,
        placed_on_market_date: None,
        manufacturing_date: None,
        manufacturing_place: None,
        battery_model_id: None,
        battery_passport_number: None,
    }
}
