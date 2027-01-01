//! The battery elements of the public document, and the public elements of each subgroup.
//!
//! **No carbon footprint.** The model's documents name no carbon footprint element, in any of
//! the four documents of any subgroup, so what a passport states about it
//! (`carbonFootprintDeclaration`, and the legacy `carbonFootprintClass`) has nothing to be
//! emitted as, and nothing to be listed as omitted: [`Omitted`](super::Omitted) lists the
//! elements the model names. A declaration is therefore never projected, and a test pins that
//! no key of the documents carries it.

use dpp_domain::{BatteryData, ChemicalSymbols, Passport};
use serde_json::{Map, Value, json};

use super::draft::Draft;
use super::values::Range;
use super::{AccessLevel, ProjectionError, Subgroup, country, values, vocabulary};

const PUB: AccessLevel = AccessLevel::Pub;

/// Emit the public battery elements, then the public elements of `subgroup`.
pub(super) fn emit(
    draft: &mut Draft,
    passport: &Passport,
    battery: &BatteryData,
    subgroup: Subgroup,
) -> Result<(), ProjectionError> {
    draft.emit(
        PUB,
        "batteryCategory",
        json!(vocabulary::category(&battery.battery_type)?),
    );
    identification(draft, passport, battery);
    manufacturing_place(draft, passport, battery)?;
    draft.put(
        PUB,
        "manufacturingDate",
        battery
            .manufacturing_date
            .map(|at| json!(values::year_month(at))),
        "the date of manufacture is not recorded",
    );
    draft.put_unit(
        PUB,
        "batteryWeight",
        vocabulary::KILOGRAM,
        battery.battery_weight_kg,
        "the battery weight is not recorded",
    );
    draft.put_unit(
        PUB,
        "batteryCapacity",
        vocabulary::AMPERE_HOUR,
        Some(battery.nominal_capacity_ah),
        "the nominal capacity is not recorded",
    );
    let chemistries = battery
        .battery_chemistry
        .as_slice()
        .iter()
        .map(vocabulary::chemistry)
        .collect::<Result<Vec<_>, _>>()?;
    draft.emit(PUB, "batteryChemistry", json!(chemistries));
    draft.put(
        PUB,
        "hazardousSubstances",
        hazardous_substances(battery),
        "the list of hazardous substances is not recorded",
    );
    draft.put_text(
        PUB,
        "extinguishingAgent",
        battery.extinguishing_agent.as_ref(),
        battery.usable_extinguishing_agent.is_some(),
        "the extinguishing agent is not recorded",
    );
    draft.put(
        PUB,
        "criticalRawMaterials",
        critical_raw_materials(battery)?,
        "the list of critical raw materials is not recorded",
    );
    draft.put_unit(
        PUB,
        "renewableContentShare",
        vocabulary::PERCENT,
        battery.renewable_content_pct,
        "the renewable content share is not recorded",
    );
    voltages(draft, battery);
    draft.put_unit(
        PUB,
        "originalPowerCapability",
        vocabulary::WATT,
        battery.original_power_capability_w,
        "the original power capability is not recorded",
    );
    power_limits(draft, battery);
    not_in_use_temperature_range(draft, battery);
    draft.put(
        PUB,
        "commercialWarrantyPeriod",
        battery
            .commercial_warranty_period_months
            .map(|months| json!(months)),
        "no commercial warranty period is recorded",
    );
    draft.put_unit(
        PUB,
        "internalCellResistance",
        vocabulary::OHM,
        battery
            .internal_cell_resistance_mohm
            .map(values::ohms_from_milliohms),
        "the internal cell resistance is not recorded",
    );
    draft.put_unit(
        PUB,
        "internalPackResistance",
        vocabulary::OHM,
        battery
            .internal_pack_resistance_mohm
            .map(values::ohms_from_milliohms),
        "the internal pack resistance is not recorded",
    );
    draft.put_unit(
        PUB,
        "cycleLifeDischargeCRate",
        vocabulary::RECIPROCAL_HOUR,
        battery.cycle_life_discharge_c_rate,
        "the discharge C-rate of the cycle-life test is not recorded",
    );
    separate_collection(draft, battery);
    draft.put(
        PUB,
        "chemicalSymbol",
        chemical_symbols(battery)?,
        "no chemical symbol is recorded",
    );
    match &battery.eu_declarations_of_conformity {
        Some(declarations) => {
            draft.put_documents(PUB, "euDeclarationOfConformity", Some(declarations));
        }
        // A passport from before v3.0.0 holds one under the earlier key.
        None => draft.put_document(
            PUB,
            "euDeclarationOfConformity",
            battery.eu_declaration_of_conformity_document.as_ref(),
        ),
    }
    waste_battery_information(draft, battery);
    subgroup_elements(draft, battery, subgroup);
    Ok(())
}

/// The Art. 13(5) symbols the battery is marked with, from the list of symbols, which holds each once
/// and, where that is absent or empty, from the single legacy symbol.
fn chemical_symbols(battery: &BatteryData) -> Result<Option<Value>, ProjectionError> {
    let listed = battery
        .chemical_symbols
        .as_ref()
        .map_or(&[][..], ChemicalSymbols::as_slice);
    let legacy = battery.hazard_symbol.filter(|_| listed.is_empty());
    let mut iris: Vec<String> = Vec::new();
    for symbol in listed.iter().copied().chain(legacy) {
        iris.push(vocabulary::chemical_symbol(symbol.value())?);
    }
    Ok((!iris.is_empty()).then(|| json!(iris)))
}

/// The ten items of the Art. 74(1) information the model asks for, each keyed by language.
const WASTE_ITEMS: [&str; 10] = [
    "wasteBatteryPreventionManagementInfo.endUserRoleInWastePrevention",
    "wasteBatteryPreventionManagementInfo.endUserRoleInSeparateCollection",
    "wasteBatteryPreventionManagementInfo.separateCollectionPoints",
    "wasteBatteryPreventionManagementInfo.takeBackCollectionPoints",
    "wasteBatteryPreventionManagementInfo.preparationForReuseFacilities",
    "wasteBatteryPreventionManagementInfo.preparationForRepurposingFacilities",
    "wasteBatteryPreventionManagementInfo.wasteBatteryTreatmentFacilities",
    "wasteBatteryPreventionManagementInfo.wasteBatterySafetyInstructions",
    "wasteBatteryPreventionManagementInfo.batteryLabelSymbolMeaning",
    "wasteBatteryPreventionManagementInfo.batterySubstancesImpact",
];

/// The model's element for the Art. 74(1) information, and the prefix of each item's own name.
const WASTE_BLOCK: &str = "wasteBatteryPreventionManagementInfo";

/// The waste-battery information is stated whole or not at all: the model's element holds
/// all ten items and requires each. When every item is recorded the element is emitted, each
/// item as its language map. Otherwise the element is left out, and so is each item that is
/// not recorded, with its reason.
///
/// The single legacy text, `wasteBatteryInformation`, is never read as any one of the ten, and
/// it records no language, so it states none of them.
fn waste_battery_information(draft: &mut Draft, battery: &BatteryData) {
    const NOT_RECORDED: &str = "the item is not recorded";
    let management = battery.waste_battery_management.as_ref();
    let stated = management.map(|m| {
        [
            &m.end_user_role_in_waste_prevention,
            &m.end_user_role_in_separate_collection,
            &m.separate_collection_points,
            &m.take_back_collection_points,
            &m.preparation_for_reuse_facilities,
            &m.preparation_for_repurposing_facilities,
            &m.waste_battery_treatment_facilities,
            &m.waste_battery_safety_instructions,
            &m.battery_label_symbol_meaning,
            &m.battery_substances_impact,
        ]
    });
    let Some(stated) = stated else {
        let reason = if battery.waste_battery_information.is_some() {
            "the passport states the information only as one plain text with no language, which is not read as any of the ten items, and the model keys each item by language"
        } else {
            "the waste-battery information is not recorded"
        };
        draft.omit(PUB, WASTE_BLOCK, reason);
        for item in WASTE_ITEMS {
            draft.omit(PUB, item, NOT_RECORDED);
        }
        return;
    };
    if stated.iter().all(|text| text.is_some()) {
        let block: Map<String, Value> = WASTE_ITEMS
            .iter()
            .zip(stated)
            .filter_map(|(element, text)| {
                let member = element.strip_prefix(WASTE_BLOCK)?.trim_start_matches('.');
                Some((member.to_owned(), values::language_keyed(text.as_ref()?)))
            })
            .collect();
        draft.emit(PUB, WASTE_BLOCK, Value::Object(block));
        return;
    }
    draft.omit(
        PUB,
        WASTE_BLOCK,
        "the model's element holds all ten items together, and not every one is recorded, so none is stated",
    );
    for (item, text) in WASTE_ITEMS.into_iter().zip(stated) {
        if text.is_none() {
            draft.omit(PUB, item, NOT_RECORDED);
        }
    }
}

/// The model's `notInUseTemperatureRange`: the range and the test it was measured under, which
/// the model states together and requires both of. The plain-text test of an earlier schema
/// version records no language, so a passport that holds only that one states no range here.
fn not_in_use_temperature_range(draft: &mut Draft, battery: &BatteryData) {
    const ELEMENT: &str = "notInUseTemperatureRange";
    let range = match values::temperature_range(battery.not_in_use_temperature_range) {
        Range::Absent => {
            draft.omit(
                PUB,
                ELEMENT,
                "the not-in-use temperature range is not recorded",
            );
            return;
        }
        Range::NotFinite => {
            draft.omit(PUB, ELEMENT, values::NOT_FINITE);
            return;
        }
        Range::Stated(range) => range,
    };
    let Some(test) = battery.not_in_use_temperature_range_test.as_ref() else {
        let reason = if battery.not_in_use_temperature_reference_test.is_some() {
            values::PLAIN_TEXT_HAS_NO_LANGUAGE
        } else {
            "the test the not-in-use temperature range was measured under is not recorded, and the model requires it with the range"
        };
        draft.omit(PUB, ELEMENT, reason);
        return;
    };
    draft.emit(
        PUB,
        ELEMENT,
        json!({
            "notInUseTemperatureRangeTest": values::language_keyed(test),
            "valueRange": range,
        }),
    );
}

/// The model's `batteryIdentification`. A model identifier and a batch number are
/// stated together or not at all, as the model's own dependency between them
/// requires; a serial number, a product number and another identification element
/// each stand alone.
fn identification(draft: &mut Draft, passport: &Passport, battery: &BatteryData) {
    let model = battery
        .battery_model_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let batch = passport
        .batch_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let serial = passport
        .serial_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    const NO_MODEL: &str = "no model identifier is recorded";
    const NO_BATCH: &str = "no batch number is recorded";
    const NEEDS_BATCH: &str =
        "the model identifier needs a batch number beside it, and none is recorded";
    const NEEDS_MODEL: &str =
        "the batch number needs a model identifier beside it, and none is recorded";

    let mut object = Map::new();
    match (model, batch) {
        (Some(model), Some(batch)) => {
            object.insert("modelIdentifier".to_owned(), json!(model));
            object.insert("batchNumber".to_owned(), json!(batch));
        }
        (Some(_), None) => {
            draft.omit(PUB, "batteryIdentification.modelIdentifier", NEEDS_BATCH);
            draft.omit(PUB, "batteryIdentification.batchNumber", NO_BATCH);
        }
        (None, Some(_)) => {
            draft.omit(PUB, "batteryIdentification.modelIdentifier", NO_MODEL);
            draft.omit(PUB, "batteryIdentification.batchNumber", NEEDS_MODEL);
        }
        (None, None) => {
            draft.omit(PUB, "batteryIdentification.modelIdentifier", NO_MODEL);
            draft.omit(PUB, "batteryIdentification.batchNumber", NO_BATCH);
        }
    }
    match serial {
        Some(serial) => {
            object.insert("serialNumber".to_owned(), json!(serial));
        }
        None => draft.omit(
            PUB,
            "batteryIdentification.serialNumber",
            "no serial number is recorded",
        ),
    }
    // The product number and the other element each identify the battery on their own.
    for (key, element, value, reason) in [
        (
            "productNumber",
            "batteryIdentification.productNumber",
            battery.battery_product_number.as_deref(),
            "no product number is recorded",
        ),
        (
            "otherIdentificationElement",
            "batteryIdentification.otherIdentificationElement",
            battery.battery_other_identification_element.as_deref(),
            "no other identification element is recorded",
        ),
    ] {
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            Some(value) => {
                object.insert(key.to_owned(), json!(value));
            }
            None => draft.omit(PUB, element, reason),
        }
    }
    draft.put(
        PUB,
        "batteryIdentification",
        (!object.is_empty()).then_some(Value::Object(object)),
        "none of a model identifier with a batch number, a serial number, a product number or another identification element is recorded",
    );
}

/// The manufacturing place's country, town and region.
///
/// **The facility wins.** Where the passport's facility states a country and a
/// town or a region, the place is read from those: they are values of their own,
/// so no text convention stands between the passport and the model. Annex VI
/// Part A point 3 of Regulation (EU) 2023/1542 asks for "the place of
/// manufacture (geographical location of a battery manufacturing plant)", and the
/// facility is that plant. Otherwise the battery's free-text place is read as it
/// always was, so a document written before the facility held a town or a region
/// still projects. Free text is a convention and the facility is not, which is
/// why the facility is read first and the text is only the fallback.
///
/// The country is converted to the model's alpha-3 form; a code with no such form
/// is refused. Core writes the place text as `ISO-country:city`, or as a bare
/// country code. Free text with no country code gives no country, and the element
/// is left out.
fn manufacturing_place(
    draft: &mut Draft,
    passport: &Passport,
    battery: &BatteryData,
) -> Result<(), ProjectionError> {
    let place = match facility_place(passport)? {
        Some(place) => place,
        None => {
            let Some(text) = battery.manufacturing_place.as_deref() else {
                draft.omit(
                    PUB,
                    "manufacturingPlace",
                    "no manufacturing place is recorded",
                );
                return Ok(());
            };
            parse_place(text)?
        }
    };
    match (place.country, &place.city, &place.region) {
        (None, _, _) => draft.omit(
            PUB,
            "manufacturingPlace",
            "the manufacturing place is free text with no ISO country code",
        ),
        (Some(_), None, None) => draft.omit(
            PUB,
            "manufacturingPlace",
            "no city is recorded beside the country, and the model requires a city or a region",
        ),
        (Some(country), city, region) => {
            let mut object = Map::new();
            object.insert("manufacturingCountry".to_owned(), json!(country));
            if let Some(city) = city {
                object.insert("manufacturingCity".to_owned(), json!(city));
            }
            if let Some(region) = region {
                object.insert("manufacturingRegion".to_owned(), json!(region));
            }
            draft.emit(PUB, "manufacturingPlace", Value::Object(object));
        }
    }
    if place.region.is_none() {
        draft.omit(PUB, REGION, NO_REGION);
    }
    Ok(())
}

const REGION: &str = "manufacturingPlace.manufacturingRegion";
const NO_REGION: &str = "no region of manufacture is recorded";

/// A manufacturing place, split into its country, city and region.
struct Place {
    country: Option<&'static str>,
    city: Option<String>,
    region: Option<String>,
}

/// The place the passport's facility states, or `None` when it states none the
/// model can take: no facility, or one with a country and neither a town nor a
/// region. A blank value is not stated.
fn facility_place(passport: &Passport) -> Result<Option<Place>, ProjectionError> {
    let Some(facility) = passport.facility.as_ref() else {
        return Ok(None);
    };
    let stated = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    let (city, region) = (stated(&facility.locality), stated(&facility.region));
    let code = facility.country.trim();
    if code.is_empty() || (city.is_none() && region.is_none()) {
        return Ok(None);
    }
    let alpha2 = code.to_ascii_uppercase();
    let alpha3 =
        country::alpha3(&alpha2).ok_or(ProjectionError::UnmappedCountry { code: alpha2 })?;
    Ok(Some(Place {
        country: Some(alpha3),
        city,
        region,
    }))
}

fn parse_place(text: &str) -> Result<Place, ProjectionError> {
    let text = text.trim();
    let (code, city) = match text.split_once(':') {
        Some((code, city)) => (code.trim(), Some(city.trim()).filter(|c| !c.is_empty())),
        None => (text, None),
    };
    let is_code = code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphabetic());
    if !is_code {
        // A `:` promises a country code before it. Anything else is free text.
        return match city {
            Some(_) => Err(ProjectionError::UnmappedCountry {
                code: code.to_owned(),
            }),
            None => Ok(Place {
                country: None,
                city: None,
                region: None,
            }),
        };
    }
    let alpha2 = code.to_ascii_uppercase();
    let alpha3 =
        country::alpha3(&alpha2).ok_or(ProjectionError::UnmappedCountry { code: alpha2 })?;
    Ok(Place {
        country: Some(alpha3),
        city: city.map(str::to_owned),
        region: None,
    })
}

fn hazardous_substances(battery: &BatteryData) -> Option<Value> {
    let list = battery.hazardous_substances.as_ref()?;
    let mut names: Vec<&str> = Vec::new();
    for substance in list {
        if !names.contains(&substance.name.as_str()) {
            names.push(&substance.name);
        }
    }
    Some(json!(names))
}

/// The model's critical raw material concepts. A material the code list has no
/// concept for is refused, because a shorter list would state that the others do
/// not exist.
fn critical_raw_materials(battery: &BatteryData) -> Result<Option<Value>, ProjectionError> {
    let Some(list) = battery.critical_raw_materials.as_ref() else {
        return Ok(None);
    };
    let mut iris: Vec<String> = Vec::new();
    for material in list {
        let iri = vocabulary::critical_raw_material(&material.name)?;
        if !iris.contains(&iri) {
            iris.push(iri);
        }
    }
    Ok(Some(json!(iris)))
}

/// The three voltages. The model states each at a temperature range and requires it,
/// so a voltage whose range core does not hold is left out.
///
/// **A voltage is stated at its own range where core holds one, and at the range the
/// three share otherwise.** The projection has no channel that records which of the two
/// it took: [`Omitted`](super::Omitted) lists what is left out and nothing says what was
/// assumed, and a new output member would be one the model does not name. So the choice
/// is made here, in one place, and the tests pin it. A range that is stated and cannot be
/// stated in the model, because a bound is not a finite number, is the voltage's own and
/// leaves the voltage out: it is not replaced by the shared range, which would say a
/// temperature the passport did not give for that voltage.
fn voltages(draft: &mut Draft, battery: &BatteryData) {
    let shared = values::temperature_range(battery.voltage_temperature_range);
    for (element, volts, own) in [
        (
            "nominalVoltage",
            Some(battery.nominal_voltage_v),
            battery.nominal_voltage_temperature_range,
        ),
        (
            "minimalVoltage",
            battery.minimal_voltage_v,
            battery.minimal_voltage_temperature_range,
        ),
        (
            "maximumVoltage",
            battery.maximum_voltage_v,
            battery.maximum_voltage_temperature_range,
        ),
    ] {
        let range = match values::temperature_range(own) {
            Range::Absent => shared.clone(),
            stated => stated,
        };
        voltage(draft, element, volts, &range);
    }
}

fn voltage(draft: &mut Draft, element: &'static str, volts: Option<f64>, range: &Range) {
    const NO_RANGE: &str =
        "the temperature range the voltage is stated at is not recorded, and the model requires it";
    let Some(volts) = volts else {
        draft.omit(PUB, element, "the voltage is not recorded");
        return;
    };
    match range {
        Range::Stated(range) => {
            let pair = values::unit_with_range(vocabulary::VOLT, volts, Some(range.clone()));
            draft.put(PUB, element, pair, values::NOT_FINITE);
        }
        Range::Absent => draft.omit(PUB, element, NO_RANGE),
        Range::NotFinite => draft.omit(PUB, element, values::NOT_FINITE),
    }
}

/// The power limits, the lower and the upper, as the model's unlabelled list. A
/// limit that equals the other is stated once, since the model's list is unique.
fn power_limits(draft: &mut Draft, battery: &BatteryData) {
    const NONE_RECORDED: &str = "no power limit is recorded";
    let limits: Vec<f64> = [battery.power_limit_min_w, battery.power_limit_max_w]
        .into_iter()
        .flatten()
        .collect();
    if limits.is_empty() {
        draft.omit(PUB, "powerLimit", NONE_RECORDED);
        return;
    }
    let range = match values::temperature_range(battery.power_temperature_range) {
        Range::Absent => None,
        Range::Stated(range) => Some(range),
        Range::NotFinite => {
            draft.omit(PUB, "powerLimit", values::NOT_FINITE);
            return;
        }
    };
    let mut items: Vec<Value> = Vec::new();
    for watts in limits {
        // A limit that is not a finite number is not stated, and the other one is.
        let Some(item) = values::unit_with_range(vocabulary::WATT, watts, range.clone()) else {
            continue;
        };
        if !items.contains(&item) {
            items.push(item);
        }
    }
    draft.put(
        PUB,
        "powerLimit",
        (!items.is_empty()).then_some(Value::Array(items)),
        values::NOT_FINITE,
    );
}

/// `separateCollectionSymbol` is read from the statement that the symbol is applied, and
/// from nothing else. The model's element is `true` or absent, so a statement that it is
/// not applied and no statement at all are both left out, each with its own reason. The
/// text of `markingInformation` is not read: a marking that says something is not the
/// statement that this symbol is on the battery.
fn separate_collection(draft: &mut Draft, battery: &BatteryData) {
    match battery.separate_collection_symbol_applied {
        Some(true) => draft.emit(PUB, "separateCollectionSymbol", Value::Bool(true)),
        Some(false) => draft.omit(
            PUB,
            "separateCollectionSymbol",
            "the separate-collection symbol is stated as not applied, and the model's element holds only true",
        ),
        None => draft.omit(
            PUB,
            "separateCollectionSymbol",
            "whether the separate-collection symbol is applied is not stated",
        ),
    }
}

/// The public elements that differ by subgroup. The EV subgroup alone has the
/// exhaustion threshold; the cycle-life elements are public in all three.
fn subgroup_elements(draft: &mut Draft, battery: &BatteryData, subgroup: Subgroup) {
    if subgroup == Subgroup::Evb {
        draft.put_unit(
            PUB,
            "capacityExhaustionThreshold",
            vocabulary::PERCENT,
            battery.capacity_threshold_for_exhaustion_pct,
            "the capacity threshold for exhaustion is not recorded",
        );
    }
    draft.put_unit(
        PUB,
        "cycleLifeChargeCRate",
        vocabulary::RECIPROCAL_HOUR,
        battery.cycle_life_test_c_rate,
        "the C-rate of the cycle-life test is not recorded",
    );
    draft.put_text(
        PUB,
        "cycleLifeReferenceTest",
        battery.cycle_life_reference_test.as_ref(),
        battery.expected_lifetime_reference_test.is_some(),
        "the reference test of the cycle lifetime is not recorded",
    );
    draft.put_cycles(
        PUB,
        "expectedLifetimeCycles",
        battery.expected_lifetime_cycles,
        "the expected lifetime in cycles is not recorded",
    );
    draft.put_unit(
        PUB,
        "initialRoundTripEnergyEfficiency",
        vocabulary::PERCENT,
        battery.initial_round_trip_efficiency_pct,
        "the initial round-trip energy efficiency is not recorded",
    );
    draft.put_unit(
        PUB,
        "roundTripEfficiencyAtHalfCycleLife",
        vocabulary::PERCENT,
        battery.round_trip_efficiency_at_half_cycle_life_pct,
        "the round-trip energy efficiency at half cycle life is not recorded",
    );
}
