use dpp_domain::BatteryData;

use crate::builder::AasError;
use crate::mapper::{members, set_value_type};
use crate::model::{
    AasCollection, AasDataType, AasReference, AasSemId, AasSubmodel, AasSubmodelElement,
};
use crate::property::{
    date_property, date_time_property, double_property, enum_wire_str, integer_property,
    multi_language_property, opt_enum_wire_str, string_property,
};
use crate::semantic_ids;
use crate::templates::SubmodelTemplate;

// The Catena-X Battery Pass aspect model is a candidate here; its correspondence to this
// submodel's field set is not yet established. See the `catena-x-battery-pass` vocabulary
// record in `dpp-vocab`.
/// Odal Node battery technical data template.
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "battery",
    semantic_id: "urn:odal-node:aas:submodel-template:battery-technical-data:1.0",
    version: "1.0",
};

pub(super) fn build_battery_submodel(
    b: &BatteryData,
    passport_id: &str,
) -> Result<AasSubmodel, AasError> {
    let mut elements = vec![
        chemistry(&b.battery_chemistry),
        double_property("nominalVoltageV", b.nominal_voltage_v, None),
        double_property("nominalCapacityAh", b.nominal_capacity_ah, None),
    ];
    // Optional from schema v2.8.0. Emitted in the position it always had, so a
    // record carrying one projects exactly as before.
    if let Some(co2e) = b.co2e_per_unit_kg {
        elements.push(double_property(
            "co2ePerUnitKg",
            co2e,
            Some(semantic_ids::CO2E_PER_UNIT),
        ));
    }
    elements.push(string_property(
        "batteryType",
        &enum_wire_str(&b.battery_type),
        None,
    ));

    macro_rules! push_opt_double {
        ($opt:expr, $id:literal) => {
            if let Some(v) = $opt {
                elements.push(double_property($id, v, None));
            }
        };
    }
    macro_rules! push_opt_str {
        ($opt:expr, $id:literal) => {
            if let Some(ref v) = $opt {
                elements.push(string_property($id, v, None));
            }
        };
    }

    if let Some(cycles) = b.expected_lifetime_cycles {
        elements.push(integer_property(
            "expectedLifetimeCycles",
            i64::from(cycles),
            None,
        ));
    }
    if let Some(status) = b.battery_status {
        elements.push(string_property(
            "batteryStatus",
            &enum_wire_str(&status),
            None,
        ));
    }

    push_opt_double!(b.recycled_content_cobalt_pct, "recycledContentCobaltPct");
    push_opt_double!(b.recycled_content_lithium_pct, "recycledContentLithiumPct");
    push_opt_double!(b.recycled_content_nickel_pct, "recycledContentNickelPct");
    push_opt_double!(b.state_of_health_pct.flatten(), "stateOfHealthPct");
    push_opt_double!(b.rated_capacity_kwh, "ratedCapacityKwh");
    push_opt_double!(b.rated_energy_wh, "ratedEnergyWh");
    push_opt_double!(b.battery_weight_kg, "batteryWeightKg");
    push_opt_double!(
        b.initial_round_trip_efficiency_pct,
        "initialRoundTripEfficiencyPct"
    );
    push_opt_double!(
        b.round_trip_efficiency_at_half_cycle_life_pct,
        "roundTripEfficiencyAtHalfCycleLifePct"
    );
    push_opt_double!(
        b.internal_cell_resistance_mohm,
        "internalCellResistanceMohm"
    );
    push_opt_double!(
        b.internal_pack_resistance_mohm,
        "internalPackResistanceMohm"
    );
    // Annex XIII point 1 technical characteristics.
    //
    // # What this submodel deliberately does not carry
    //
    // Collected here so an omission reads as a decision rather than an
    // oversight — a distinction the absence itself cannot make:
    //
    // - **Document-shaped point 1 items** — `euDeclarationOfConformity`,
    //   `euDeclarationOfConformityDocument`, `euDeclarationsOfConformity`, `markingInformation`,
    //   `wasteBatteryInformation`, `wasteBatteryManagement`,
    //   `separateCollectionSymbolApplied` (the statement about a marking, beside
    //   `markingInformation`),
    //   `dueDiligenceAssurances` (a list of references to assurance documents),
    //   `dueDiligenceOperatorScope` (a statement about the operator) and
    //   `carbonFootprintDeclaration` (a declaration whose study and review are documents,
    //   and which the guidance has not filled yet).
    //   This submodel is a
    //   technical-data snapshot, and a reference to a document is not a
    //   property of the asset.
    // - **Annex XIII points 2 and 3** — `componentPartNumbers`,
    //   `sparePartsContacts`, `sparePartsDocument`, `safetyMeasures`,
    //   `safetyMeasuresDocument`, `testReportResults`, `testReportDocument`,
    //   `detailedComposition`. Same reason: documents and contacts. The one
    //   exception is the dismantling information, projected as a reference
    //   like the `disassemblyInstructionsUrl` it supersedes, one for each document
    //   of its list. Only the link projects: the media type, the title and the integrity
    //   of a reference do not. They are still carried on the passport
    //   and still gated by their disclosure classes; they just do not project.
    // - **Texts keyed by language that are not properties of the asset**: the ten items
    //   of `wasteBatteryManagement` and `detailedComposition` are the document-shaped
    //   items listed above, and `usageHistory.negativeEventsDescription` is point 4(d)
    //   below. Only the extinguishing agent and the two reference tests project as a
    //   `MultiLanguageProperty`.
    // - **Point 4(d) `usageHistory`** — see the note beside
    //   `dynamicPerformance` below.
    // - **Legacy figures** — `internalResistanceMohm` and `roundTripEfficiencyPct` do not
    //   say which measurement they are, so they are not a technical property. The fields
    //   that replaced them project.
    //
    // `expectedLifetime` and `stateOfHealth` are in none of those categories: both are
    // measurements of the battery and belong in a technical snapshot. They project with
    // every member they state.
    let mut measured = members(b, |key| matches!(key, "expectedLifetime" | "stateOfHealth"));
    set_value_type(&mut measured, "putIntoServiceDate", &AasDataType::Date);
    set_value_type(&mut measured, "recordedAt", &AasDataType::DateTime);
    elements.extend(measured);
    push_opt_double!(b.minimal_voltage_v, "minimalVoltageV");
    push_opt_double!(b.maximum_voltage_v, "maximumVoltageV");
    push_opt_double!(b.original_power_capability_w, "originalPowerCapabilityW");
    push_opt_double!(b.power_limit_min_w, "powerLimitMinW");
    push_opt_double!(b.power_limit_max_w, "powerLimitMaxW");
    push_opt_double!(b.renewable_content_pct, "renewableContentPct");
    push_opt_double!(
        b.capacity_threshold_for_exhaustion_pct,
        "capacityThresholdForExhaustionPct"
    );
    push_opt_double!(b.cycle_life_test_c_rate, "cycleLifeTestCRate");
    push_opt_double!(b.cycle_life_discharge_c_rate, "cycleLifeDischargeCRate");
    // Model-level values with their unit in the key, as their neighbours have.
    push_opt_double!(b.certified_usable_energy_kwh, "certifiedUsableEnergyKwh");
    push_opt_double!(b.power_to_energy_ratio_w_per_wh, "powerToEnergyRatioWPerWh");
    push_opt_double!(b.operating_temp_min_c, "operatingTempMinC");
    push_opt_double!(b.operating_temp_max_c, "operatingTempMaxC");
    push_opt_double!(b.recycled_content_lead_pct, "recycledContentLeadPct");
    // The class never travels without the ruleset that produced it. Its own
    // type says why: "the same label denotes different thresholds under
    // different revisions of the scale, and Art. 7(2) requires those thresholds
    // to be reviewed every three years". A bare `B` in an exported AAS is not a
    // weaker claim than a qualified one — it is an unfalsifiable one, because a
    // consumer cannot tell which scale it was measured against.
    if let Some(s) = opt_enum_wire_str(&b.carbon_footprint_class) {
        elements.push(string_property("carbonFootprintClass", &s, None));
    }
    push_opt_str!(
        b.carbon_footprint_class_ruleset_id,
        "carbonFootprintClassRulesetId"
    );
    push_opt_str!(
        b.carbon_footprint_class_ruleset_version,
        "carbonFootprintClassRulesetVersion"
    );
    push_opt_str!(b.soh_methodology, "sohMethodology");

    // Annex VI Part A identity — points 2 (the battery-identifying half), 3 and
    // 4, plus the Art. 77(3) unique identifier. They project here rather than
    // into `ProductIdentification` because that submodel is built from the
    // passport envelope and never sees product group data; this is the only place they
    // can reach a consumer at all.
    push_opt_str!(b.battery_model_id, "batteryModelId");
    push_opt_str!(b.battery_product_number, "batteryProductNumber");
    push_opt_str!(
        b.battery_other_identification_element,
        "batteryOtherIdentificationElement"
    );
    push_opt_str!(b.battery_passport_number, "batteryPassportNumber");
    push_opt_str!(b.manufacturing_place, "manufacturingPlace");
    if let Some(when) = b.manufacturing_date {
        elements.push(date_time_property("manufacturingDate", when));
    }

    // Annex VI Part A points 8 and 9, and the Annex XIII point 1 conditions
    // that qualify the figures above. All are properties of the asset rather
    // than documents about it, so the exclusion stated further up does not
    // reach them.
    push_opt_str!(b.usable_extinguishing_agent, "usableExtinguishingAgent");
    push_opt_str!(
        b.expected_lifetime_reference_test,
        "expectedLifetimeReferenceTest"
    );
    push_opt_str!(
        b.not_in_use_temperature_reference_test,
        "notInUseTemperatureReferenceTest"
    );
    // The texts keyed by language, beside the plain strings they supersede. A plain string is
    // projected as it is stored and is never given a language here.
    for (id_short, text) in [
        ("extinguishingAgent", &b.extinguishing_agent),
        ("cycleLifeReferenceTest", &b.cycle_life_reference_test),
        (
            "notInUseTemperatureRangeTest",
            &b.not_in_use_temperature_range_test,
        ),
    ] {
        if let Some(text) = text {
            elements.push(multi_language_property(id_short, text, None)?);
        }
    }
    if let Some(ref sym) = b.hazard_symbol {
        elements.push(string_property("hazardSymbol", &enum_wire_str(sym), None));
    }
    // Annex XIII point 1(q), Art. 13(5): every symbol the battery is marked with.
    // The symbols themselves, so a property of the asset like the single one above.
    if let Some(symbols) = b
        .chemical_symbols
        .as_ref()
        .map(dpp_domain::ChemicalSymbols::as_slice)
        .filter(|s| !s.is_empty())
    {
        let items = symbols
            .iter()
            .enumerate()
            .map(|(i, sym)| {
                string_property(&format!("chemicalSymbol_{i}"), &enum_wire_str(sym), None)
            })
            .collect();
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "chemicalSymbols".to_owned(),
                value: items,
                semantic_id: None,
            },
        ));
    }
    if let Some(months) = b.commercial_warranty_period_months {
        elements.push(integer_property(
            "commercialWarrantyPeriodMonths",
            i64::from(months),
            None,
        ));
    }
    if let Some(year) = b.recycled_content_reporting_year {
        elements.push(integer_property(
            "recycledContentReportingYear",
            i64::from(year),
            None,
        ));
    }
    if let Some(date) = b.placed_on_market_date {
        elements.push(date_property("placedOnMarketDate", date));
    }

    // Annex XIII point 1(h), (i) and (l) each attach a temperature range to a
    // figure. The range is two numbers that mean nothing apart, so it projects
    // as a collection rather than two loose properties named by convention.
    for (label, opt_range) in [
        ("voltageTemperatureRange", b.voltage_temperature_range),
        (
            "minimalVoltageTemperatureRange",
            b.minimal_voltage_temperature_range,
        ),
        (
            "nominalVoltageTemperatureRange",
            b.nominal_voltage_temperature_range,
        ),
        (
            "maximumVoltageTemperatureRange",
            b.maximum_voltage_temperature_range,
        ),
        ("powerTemperatureRange", b.power_temperature_range),
        ("notInUseTemperatureRange", b.not_in_use_temperature_range),
    ] {
        if let Some(range) = opt_range {
            elements.push(AasSubmodelElement::SubmodelElementCollection(
                AasCollection {
                    id_short: label.to_owned(),
                    value: vec![
                        double_property("minC", range.min_c, None),
                        double_property("maxC", range.max_c, None),
                    ],
                    semantic_id: None,
                },
            ));
        }
    }

    // The self-discharge rate of the model when new. A rate means nothing without its
    // unit, so it projects as a collection, as a temperature range does.
    if let Some(rate) = b.initial_self_discharge_rate {
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "initialSelfDischargeRate".to_owned(),
                value: vec![
                    double_property("value", rate.value, None),
                    string_property("unit", &enum_wire_str(&rate.unit), None),
                ],
                semantic_id: None,
            },
        ));
    }

    // Annex VI Part A point 8 — the substances themselves, not a document about
    // them, and the one place a public reader learns what is in the battery
    // beyond its chemistry.
    if let Some(ref subs) = b.hazardous_substances {
        let items = subs
            .iter()
            .enumerate()
            .map(|(i, hs)| {
                let mut hs_elems = vec![string_property("name", &hs.name, None)];
                if let Some(ref cas) = hs.cas_number {
                    hs_elems.push(string_property("casNumber", cas, None));
                }
                if let Some(pct) = hs.concentration_pct {
                    hs_elems.push(double_property("concentrationPct", pct, None));
                }
                AasSubmodelElement::SubmodelElementCollection(AasCollection {
                    id_short: format!("hazardousSubstance_{i}"),
                    value: hs_elems,
                    semantic_id: None,
                })
            })
            .collect();
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "hazardousSubstances".to_owned(),
                value: items,
                semantic_id: None,
            },
        ));
    }

    if let Some(ref url) = b.due_diligence_url {
        elements.push(AasSubmodelElement::ReferenceElement(
            AasReference::external("dueDiligenceUrl", url),
        ));
    }
    if let Some(ref url) = b.disassembly_instructions_url {
        elements.push(AasSubmodelElement::ReferenceElement(
            AasReference::external("disassemblyInstructionsUrl", url),
        ));
    }
    // One reference element to each document, as the single link was projected, under a
    // collection of the key's name so that no two siblings share an `idShort`.
    if let Some(ref documents) = b.dismantling_information_document {
        let references = documents
            .as_slice()
            .iter()
            .enumerate()
            .map(|(i, document)| {
                AasSubmodelElement::ReferenceElement(AasReference::external(
                    &format!("dismantlingInformationDocument_{i}"),
                    document.url(),
                ))
            })
            .collect();
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "dismantlingInformationDocument".to_owned(),
                value: references,
                semantic_id: None,
            },
        ));
    }

    for (label, opt_comps) in [
        ("cathodeMaterial", &b.cathode_material),
        ("anodeMaterial", &b.anode_material),
        ("electrolyteMaterial", &b.electrolyte_material),
    ] {
        if let Some(comps) = opt_comps {
            let items = comps
                .iter()
                .enumerate()
                .map(|(i, mc)| {
                    let mut mc_elems = vec![
                        string_property("name", &mc.name, None),
                        double_property("weightPct", mc.weight_pct, None),
                    ];
                    if let Some(ref cas) = mc.cas_number {
                        mc_elems.push(string_property("casNumber", cas, None));
                    }
                    AasSubmodelElement::SubmodelElementCollection(AasCollection {
                        id_short: format!("{label}_{i}"),
                        value: mc_elems,
                        semantic_id: None,
                    })
                })
                .collect();
            elements.push(AasSubmodelElement::SubmodelElementCollection(
                AasCollection {
                    id_short: label.to_owned(),
                    value: items,
                    semantic_id: None,
                },
            ));
        }
    }

    // Annex XIII point 4(a), measured per battery. Nested rather than flattened
    // for the same reason the domain type is: a declared model figure and a
    // measured one are different claims and must not sit side by side under
    // near-identical names.
    //
    // Point 4(d) — `usageHistory` — is deliberately **not** projected. It is a
    // set of time series, and this submodel is a technical-data snapshot; a
    // consumer wanting use history wants the passport, not an AAS property.
    if let Some(ref dp) = b.dynamic_performance {
        let mut dyn_elems = Vec::new();
        for (label, value) in [
            ("ratedCapacityAh", dp.rated_capacity_ah),
            ("capacityFadePct", dp.capacity_fade_pct),
            ("powerW", dp.power_w),
            ("powerFadePct", dp.power_fade_pct),
            ("internalResistanceMohm", dp.internal_resistance_mohm),
            (
                "internalResistanceIncreasePct",
                dp.internal_resistance_increase_pct,
            ),
            ("roundTripEfficiencyPct", dp.round_trip_efficiency_pct),
            (
                "roundTripEfficiencyFadePct",
                dp.round_trip_efficiency_fade_pct,
            ),
            ("expectedLifetimeYears", dp.expected_lifetime_years),
            ("remainingUsableEnergyKwh", dp.remaining_usable_energy_kwh),
        ] {
            if let Some(v) = value {
                dyn_elems.push(double_property(label, v, None));
            }
        }
        if let Some(cycles) = dp.expected_lifetime_cycles {
            dyn_elems.push(integer_property(
                "expectedLifetimeCycles",
                i64::from(cycles),
                None,
            ));
        }
        if !dyn_elems.is_empty() {
            elements.push(AasSubmodelElement::SubmodelElementCollection(
                AasCollection {
                    id_short: "dynamicPerformance".to_owned(),
                    value: dyn_elems,
                    semantic_id: None,
                },
            ));
        }
    }

    if let Some(ref crms) = b.critical_raw_materials {
        let items = crms
            .iter()
            .enumerate()
            .map(|(i, crm)| {
                let mut crm_elems = vec![string_property("name", &crm.name, None)];
                if let Some(ref cas) = crm.cas_number {
                    crm_elems.push(string_property("casNumber", cas, None));
                }
                if let Some(wg) = crm.weight_grams {
                    crm_elems.push(double_property("weightGrams", wg, None));
                }
                if let Some(ref country) = crm.country_of_origin {
                    crm_elems.push(string_property("countryOfOrigin", country, None));
                }
                AasSubmodelElement::SubmodelElementCollection(AasCollection {
                    id_short: format!("criticalRawMaterial_{i}"),
                    value: crm_elems,
                    semantic_id: None,
                })
            })
            .collect();
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "criticalRawMaterials".to_owned(),
                value: items,
                semantic_id: None,
            },
        ));
    }

    Ok(AasSubmodel {
        id: format!("urn:odal-node:dpp:{passport_id}:battery-technical-data"),
        id_short: "BatteryTechnicalData".into(),
        model_type: "Submodel".into(),
        kind: "Instance".into(),
        semantic_id: Some(AasSemId::external(TEMPLATE.semantic_id)),
        submodel_elements: elements,
    })
}

/// The chemistry in the form the passport states it: one property for the one text of a passport
/// from before schema v3.0.0, and a collection with one property for each entry of a list.
fn chemistry(stated: &dpp_domain::BatteryChemistries) -> AasSubmodelElement {
    if let Some(text) = stated.earlier_text() {
        return string_property("batteryChemistry", text, None);
    }
    AasSubmodelElement::SubmodelElementCollection(AasCollection {
        id_short: "batteryChemistry".to_owned(),
        value: stated
            .as_slice()
            .iter()
            .enumerate()
            .map(|(i, chemistry)| {
                string_property(&format!("batteryChemistry_{i}"), chemistry.code(), None)
            })
            .collect(),
        semantic_id: None,
    })
}
