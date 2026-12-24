//! The fully populated sample of each typed product group: every `Option` set, every
//! nested object filled and every array holding a filled element.
//!
//! The literals name every field of their type, so a field added to a type fails to
//! compile here until its sample sets it.

use chrono::{DateTime, NaiveDate, TimeZone, Utc};

use crate::identifier::ProductIdentifier;
use crate::product_group::data::electronics::{
    IndexScopeExclusion, PriorityPartScores, RepairabilityIndexDeclaration,
};
use crate::product_group::*;
use crate::test_support::{
    sample_carbon_footprint_declaration, sample_document, sample_documents,
    sample_due_diligence_assurances, sample_state_of_charge_histogram,
    sample_temperature_histogram, sample_text, sample_waste_battery_management,
};

pub(super) fn gs1_identifier() -> ProductIdentifier {
    ProductIdentifier::gs1(crate::Gtin::parse("09506000134352").expect("valid GTIN literal"))
}

fn on() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 6, 1).expect("valid date")
}

fn at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 1, 12, 0, 0)
        .single()
        .expect("valid instant")
}

fn svhc() -> SvhcSubstance {
    SvhcSubstance {
        cas_number: "117-81-7".into(),
        substance_name: "DEHP".into(),
        concentration_pct: 0.1,
        location_in_product: Some("trim".into()),
        scip_notification_id: Some("00000000-0000-4000-8000-000000000002".into()),
    }
}

fn critical_raw_material() -> CriticalRawMaterial {
    CriticalRawMaterial {
        name: "cobalt".into(),
        cas_number: Some("7440-48-4".into()),
        weight_grams: Some(12.5),
        country_of_origin: Some("CD".into()),
    }
}

pub(super) fn battery() -> ProductGroupData {
    ProductGroupData::Battery(Box::new(BatteryData {
        product_identifier: gs1_identifier(),
        battery_chemistry: BatteryChemistry::Nmc,
        nominal_voltage_v: 3.2,
        nominal_capacity_ah: 100.0,
        expected_lifetime_cycles: Some(3000),
        co2e_per_unit_kg: Some(85.4),
        recycled_content_cobalt_pct: Some(12.0),
        recycled_content_lithium_pct: Some(6.0),
        recycled_content_nickel_pct: Some(9.0),
        state_of_health_pct: Some(100.0),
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
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        soh_methodology: Some("IEC 62660-1:2018".into()),
        operating_temp_min_c: Some(-20.0),
        operating_temp_max_c: Some(60.0),
        rated_energy_wh: Some(320.0),
        recycled_content_lead_pct: Some(0.0),
        battery_weight_kg: Some(15.5),
        battery_type: BatteryType::Ev,
        initial_round_trip_efficiency_pct: Some(96.0),
        round_trip_efficiency_at_half_cycle_life_pct: Some(94.5),
        round_trip_efficiency_pct: Some(95.0),
        internal_resistance_mohm: Some(1.2),
        internal_cell_resistance_mohm: Some(0.8),
        internal_pack_resistance_mohm: Some(2.4),
        placed_on_market_date: Some(on()),
        manufacturing_date: Some(at()),
        manufacturing_place: Some("DE:Munich".into()),
        battery_model_id: Some("EX-4680-LFP".into()),
        battery_passport_number: Some("00000000-0000-4000-8000-000000000001".into()),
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
        usable_extinguishing_agent: Some("dry powder".into()),
        renewable_content_pct: Some(10.0),
        minimal_voltage_v: Some(2.5),
        maximum_voltage_v: Some(3.65),
        voltage_temperature_range: Some(TemperatureRange {
            min_c: -10.0,
            max_c: 45.0,
        }),
        original_power_capability_w: Some(4000.0),
        power_limit_min_w: Some(0.0),
        power_limit_max_w: Some(2000.0),
        power_temperature_range: Some(TemperatureRange {
            min_c: -20.0,
            max_c: 60.0,
        }),
        expected_lifetime_reference_test: Some("IEC 62660-1:2018".into()),
        capacity_threshold_for_exhaustion_pct: Some(80.0),
        not_in_use_temperature_range: Some(TemperatureRange {
            min_c: -10.0,
            max_c: 35.0,
        }),
        not_in_use_temperature_reference_test: Some("IEC 62620".into()),
        commercial_warranty_period_months: Some(96),
        cycle_life_test_c_rate: Some(1.0),
        marking_information: Some("Li-ion, see the label".into()),
        hazard_symbol: Some(HazardSymbol::Lead),
        eu_declaration_of_conformity: Some("https://example.com/declaration".into()),
        waste_battery_information: Some("Return to a collection point".into()),
        component_part_numbers: Some(vec!["CELL-42".into()]),
        spare_parts_contacts: Some("spares@example.com".into()),
        safety_measures: Some("Fuse and thermal cut-off".into()),
        test_report_results: Some("pass".into()),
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
        battery_status: Some(BatteryStatus::Original),
        usage_history: Some(Box::new(UsageHistory {
            charge_discharge_cycles: Some(120),
            charging_cycles: Some(125),
            discharging_cycles: Some(118),
            negative_events: Some(vec!["overcurrent".into()]),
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
        eu_declaration_of_conformity_document: Some(sample_document("declaration-of-conformity")),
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
    }))
}

fn textile() -> ProductGroupData {
    ProductGroupData::Textile(Box::new(TextileData {
        product_identifier: gs1_identifier(),
        fibre_composition: vec![
            FibreEntry {
                fibre: "cotton".into(),
                pct: 60.0,
                country_of_origin: Some("IN".into()),
            },
            FibreEntry {
                fibre: "polyester".into(),
                pct: 40.0,
                country_of_origin: Some("CN".into()),
            },
        ],
        country_of_origin: "BD".into(),
        care_instructions: "Machine wash 40C".into(),
        chemical_compliance_standard: "OEKO-TEX 100".into(),
        recycled_content_pct: Some(15.0),
        carbon_footprint_kg_co2e: Some(4.2),
        water_use_litres: Some(120.0),
        microplastic_shedding_mg_per_wash: Some(45.0),
        repair_score: Some(6.0),
        durability_score: Some(7.0),
        expected_wash_cycles: Some(60),
        country_of_raw_material_origin: Some("IN".into()),
        svhc_substances: Some(vec![svhc()]),
        allergens: Some(vec!["nickel".into()]),
        substances_of_concern: Some(vec!["azo dyes".into()]),
        recyclability_class: Some("B".into()),
        end_of_life_instructions: Some("Return to a textile collection point".into()),
        reuse_condition: Some("good".into()),
        prior_use_cycles: Some(0),
        disassembly_instructions: Some("Remove the label".into()),
        spare_parts_available: Some(true),
        product_weight_grams: Some(250.0),
        repair_history_url: Some("https://example.com/repairs".into()),
        repair_count: Some(1),
        pef_score: Some(0.03),
    }))
}

fn steel() -> ProductGroupData {
    ProductGroupData::Steel(SteelData {
        product_identifier: gs1_identifier(),
        co2e_per_tonne_steel: 1.8,
        recycled_scrap_content_pct: 35.0,
        product_category: "flat".into(),
        country_of_origin: "DE".into(),
        production_route: SteelProductionRoute::ElectricArc,
        annual_production_tonnes: Some(250_000.0),
    })
}

fn part_scores() -> PriorityPartScores {
    PriorityPartScores {
        battery: 5,
        display_assembly: 5,
        back_cover: 5,
        front_camera: 5,
        rear_camera: 5,
        charging_port: 5,
        mechanical_button: 5,
        microphone: 5,
        speaker: 5,
        folding_mechanism: Some(5),
    }
}

fn electronics() -> ProductGroupData {
    ProductGroupData::Electronics(ElectronicsData {
        product_identifier: gs1_identifier(),
        product_category: DeviceType::Smartphone,
        energy_efficiency_class: EnergyEfficiencyClass::B,
        co2e_per_unit_kg: 120.0,
        repairability_score: Some(RepairabilityScore {
            overall: 7.5,
            criteria: vec![
                RepairCriterion {
                    name: "spare-parts-availability".into(),
                    score: 8.0,
                    weight: 0.5,
                },
                RepairCriterion {
                    name: "disassembly".into(),
                    score: 7.0,
                    weight: 0.5,
                },
            ],
        }),
        repairability_index_inputs: Some(RepairabilityIndexDeclaration {
            disassembly_depth: part_scores(),
            fasteners: part_scores(),
            tools: part_scores(),
            spare_parts: 4,
            software_updates: 3,
            repair_information: 2,
        }),
        index_scope_exclusion: Some(IndexScopeExclusion::RollableDisplay),
        spare_parts_available: Some(true),
        repair_manual_url: Some("https://example.com/repair".into()),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        svhc_substances: Some(vec![svhc()]),
        rohs_compliant: Some(true),
        critical_raw_materials: Some(vec![critical_raw_material()]),
        recycled_content_pct: Some(30.0),
        standby_power_w: Some(0.5),
        expected_lifetime_years: Some(5),
        firmware_update_until: Some(at()),
    })
}

fn construction() -> ProductGroupData {
    ProductGroupData::Construction(ConstructionData {
        product_identifier: gs1_identifier(),
        product_family: "cement".into(),
        country_of_origin: "DE".into(),
        co2e_per_functional_unit_kg: 0.8,
        functional_unit: "per tonne".into(),
        recycled_content_pct: Some(5.0),
        epd_url: Some("https://example.com/epd".into()),
        ce_marking: Some(true),
    })
}

fn tyre() -> ProductGroupData {
    ProductGroupData::Tyre(TyreData {
        product_identifier: gs1_identifier(),
        tyre_class: "C1".into(),
        fuel_efficiency_class: "B".into(),
        wet_grip_class: "A".into(),
        external_rolling_noise_db: 68.0,
        noise_performance_class: Some("B".into()),
        rolling_resistance_n_per_kn: Some(7.2),
        recycled_rubber_pct: Some(12.0),
        co2e_per_tyre_kg: Some(4.5),
    })
}

fn toy() -> ProductGroupData {
    ProductGroupData::Toy(ToyData {
        product_identifier: gs1_identifier(),
        age_group: "3-6".into(),
        primary_material: "wood".into(),
        ce_marking: true,
        country_of_origin: "DE".into(),
        svhc_substances: Some(vec![svhc()]),
        contains_battery: Some(true),
        repairability_info: Some("Replaceable sound module".into()),
    })
}

fn aluminium() -> ProductGroupData {
    ProductGroupData::Aluminium(AluminiumData {
        product_identifier: gs1_identifier(),
        alloy_grade: "6xxx".into(),
        production_route: AluminiumProductionRoute::SecondaryRecycled,
        co2e_per_tonne_kg: 1200.0,
        recycled_content_pct: 60.0,
        country_of_origin: "DE".into(),
        annual_production_tonnes: Some(12_000.0),
    })
}

fn furniture() -> ProductGroupData {
    ProductGroupData::Furniture(FurnitureData {
        product_identifier: gs1_identifier(),
        product_type: "chair".into(),
        primary_material: "solid-wood".into(),
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(9.5),
        recycled_content_pct: Some(20.0),
        repairability_score: Some(7.0),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        end_of_life_instructions: Some("Take back to a collection point".into()),
    })
}

fn mattress() -> ProductGroupData {
    ProductGroupData::Mattress(MattressData {
        product_identifier: gs1_identifier(),
        primary_material: "upholstered".into(),
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(14.0),
        recycled_content_pct: Some(8.0),
        repairability_score: Some(6.0),
        svhc_substances: Some(vec![svhc()]),
        disassembly_instructions_url: Some("https://example.com/disassembly".into()),
        end_of_life_instructions: Some("Take back to a collection point".into()),
    })
}

fn detergent() -> ProductGroupData {
    ProductGroupData::Detergent(DetergentData {
        product_identifier: gs1_identifier(),
        product_type: "laundry".into(),
        format: "liquid".into(),
        surfactants: vec![SurfactantEntry {
            name: "Sodium Laureth Sulfate".into(),
            biodegradable: true,
            concentration_band: "5-15%".into(),
            cas_number: Some("3088-31-1".into()),
        }],
        country_of_origin: "DE".into(),
        co2e_per_unit_kg: Some(0.4),
        packaging_recyclable: Some(true),
        recommended_dosage_ml: Some(60.0),
        biodegradable: Some(true),
    })
}

/// One fully populated sample per typed product group.
pub(in crate::product_group::tests) fn fully_populated_samples() -> Vec<ProductGroupData> {
    vec![
        battery(),
        textile(),
        steel(),
        electronics(),
        construction(),
        tyre(),
        toy(),
        aluminium(),
        furniture(),
        mattress(),
        detergent(),
    ]
}
