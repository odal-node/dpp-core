//! The battery elements of the public document, and the public elements of each subgroup.

use dpp_domain::{BatteryData, Passport};
use serde_json::{Map, Value, json};

use super::draft::Draft;
use super::{AccessLevel, ProjectionError, Subgroup, country, values, vocabulary};

const PUB: AccessLevel = AccessLevel::Pub;
const NO_LANGUAGE: &str =
    "the model keys this text by language, and core records no language for its text";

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
    manufacturing_place(draft, battery)?;
    draft.put(
        PUB,
        "manufacturingDate",
        battery
            .manufacturing_date
            .map(|at| json!(values::year_month(at))),
        "the date of manufacture is not recorded",
    );
    draft.put(
        PUB,
        "batteryWeight",
        battery
            .battery_weight_kg
            .map(|kg| values::unit(vocabulary::KILOGRAM, kg)),
        "the battery weight is not recorded",
    );
    draft.emit(
        PUB,
        "batteryCapacity",
        values::unit(vocabulary::AMPERE_HOUR, battery.nominal_capacity_ah),
    );
    draft.emit(
        PUB,
        "batteryChemistry",
        json!([vocabulary::chemistry(&battery.battery_chemistry)?]),
    );
    draft.put(
        PUB,
        "hazardousSubstances",
        hazardous_substances(battery),
        "the list of hazardous substances is not recorded",
    );
    draft.omit(PUB, "extinguishingAgent", NO_LANGUAGE);
    draft.put(
        PUB,
        "criticalRawMaterials",
        critical_raw_materials(battery)?,
        "the list of critical raw materials is not recorded",
    );
    draft.put(
        PUB,
        "renewableContentShare",
        battery
            .renewable_content_pct
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        "the renewable content share is not recorded",
    );
    voltages(draft, battery);
    draft.put(
        PUB,
        "originalPowerCapability",
        battery
            .original_power_capability_w
            .map(|watts| values::unit(vocabulary::WATT, watts)),
        "the original power capability is not recorded",
    );
    power_limits(draft, battery);
    draft.omit(PUB, "notInUseTemperatureRange", NO_LANGUAGE);
    draft.put(
        PUB,
        "commercialWarrantyPeriod",
        battery
            .commercial_warranty_period_months
            .map(|months| json!(months)),
        "no commercial warranty period is recorded",
    );
    draft.put(
        PUB,
        "internalCellResistance",
        battery
            .internal_cell_resistance_mohm
            .map(|mohm| values::unit(vocabulary::OHM, values::ohms_from_milliohms(mohm))),
        "the internal cell resistance is not recorded",
    );
    draft.put(
        PUB,
        "internalPackResistance",
        battery
            .internal_pack_resistance_mohm
            .map(|mohm| values::unit(vocabulary::OHM, values::ohms_from_milliohms(mohm))),
        "the internal pack resistance is not recorded",
    );
    draft.omit(
        PUB,
        "cycleLifeDischargeCRate",
        "core has no field for the discharge C-rate of the cycle-life test",
    );
    draft.put(
        PUB,
        "separateCollectionSymbol",
        separate_collection(battery),
        "no marking information is recorded, so the separate-collection marking is not asserted",
    );
    draft.put(
        PUB,
        "chemicalSymbol",
        battery
            .hazard_symbol
            .map(vocabulary::chemical_symbol)
            .transpose()?
            .map(|symbol| json!([symbol])),
        "no chemical symbol is recorded",
    );
    draft.omit(
        PUB,
        "euDeclarationOfConformity",
        "the model asks for a typed resource with a content type, and core records no content type",
    );
    draft.omit(
        PUB,
        "wasteBatteryPreventionManagementInfo",
        "core holds one text for the Article 74(1) information, and the model asks for ten separate items",
    );
    subgroup_elements(draft, battery, subgroup);
    Ok(())
}

/// The model's `batteryIdentification`. A model identifier and a batch number are
/// stated together or not at all, as the model's own dependency between them
/// requires; a serial number stands alone.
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

    let mut object = Map::new();
    match (model, batch) {
        (Some(model), Some(batch)) => {
            object.insert("modelIdentifier".to_owned(), json!(model));
            object.insert("batchNumber".to_owned(), json!(batch));
        }
        (Some(_), None) => draft.omit(
            PUB,
            "batteryIdentification.modelIdentifier",
            "the model identifier needs a batch number beside it, and none is recorded",
        ),
        (None, Some(_)) => draft.omit(
            PUB,
            "batteryIdentification.batchNumber",
            "the batch number needs a model identifier beside it, and none is recorded",
        ),
        (None, None) => {}
    }
    if let Some(serial) = serial {
        object.insert("serialNumber".to_owned(), json!(serial));
    }
    draft.omit(
        PUB,
        "batteryIdentification.productNumber",
        "core has no field for the product number",
    );
    draft.omit(
        PUB,
        "batteryIdentification.otherIdentificationElement",
        "core has no field for other identification elements",
    );
    draft.put(
        PUB,
        "batteryIdentification",
        (!object.is_empty()).then_some(Value::Object(object)),
        "neither a model identifier with a batch number nor a serial number is recorded",
    );
}

/// The manufacturing place's country and city, read from core's place text.
///
/// Core writes the place as `ISO-country:city`, or as a bare country code. The
/// country is converted to the model's alpha-3 form; a code with no such form is
/// refused. Free text with no country code gives no country, and the element is
/// left out.
fn manufacturing_place(draft: &mut Draft, battery: &BatteryData) -> Result<(), ProjectionError> {
    let Some(text) = battery.manufacturing_place.as_deref() else {
        draft.omit(
            PUB,
            "manufacturingPlace",
            "no manufacturing place is recorded",
        );
        return Ok(());
    };
    let place = parse_place(text)?;
    match (place.country, place.city) {
        (None, _) => draft.omit(
            PUB,
            "manufacturingPlace",
            "the manufacturing place is free text with no ISO country code",
        ),
        (Some(_), None) => draft.omit(
            PUB,
            "manufacturingPlace",
            "no city is recorded beside the country, and the model requires a city or a region",
        ),
        (Some(country), Some(city)) => draft.emit(
            PUB,
            "manufacturingPlace",
            json!({ "manufacturingCountry": country, "manufacturingCity": city }),
        ),
    }
    draft.omit(
        PUB,
        "manufacturingPlace.manufacturingRegion",
        "core records no region of manufacture",
    );
    Ok(())
}

/// A manufacturing place, split into its country and city.
struct Place {
    country: Option<&'static str>,
    city: Option<String>,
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
            }),
        };
    }
    let alpha2 = code.to_ascii_uppercase();
    let alpha3 =
        country::alpha3(&alpha2).ok_or(ProjectionError::UnmappedCountry { code: alpha2 })?;
    Ok(Place {
        country: Some(alpha3),
        city: city.map(str::to_owned),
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
fn voltages(draft: &mut Draft, battery: &BatteryData) {
    let range = battery
        .voltage_temperature_range
        .map(values::temperature_range);
    voltage(
        draft,
        "nominalVoltage",
        Some(battery.nominal_voltage_v),
        range.clone(),
    );
    voltage(
        draft,
        "minimalVoltage",
        battery.minimal_voltage_v,
        range.clone(),
    );
    voltage(draft, "maximumVoltage", battery.maximum_voltage_v, range);
}

fn voltage(draft: &mut Draft, element: &'static str, volts: Option<f64>, range: Option<Value>) {
    const NO_RANGE: &str =
        "the temperature range the voltage is stated at is not recorded, and the model requires it";
    match (volts, range) {
        (Some(volts), Some(range)) => draft.emit(
            PUB,
            element,
            values::unit_with_range(vocabulary::VOLT, volts, Some(range)),
        ),
        (Some(_), None) => draft.omit(PUB, element, NO_RANGE),
        (None, _) => draft.omit(PUB, element, "the voltage is not recorded"),
    }
}

/// The power limits, the lower and the upper, as the model's unlabelled list. A
/// limit that equals the other is stated once, since the model's list is unique.
fn power_limits(draft: &mut Draft, battery: &BatteryData) {
    let range = battery
        .power_temperature_range
        .map(values::temperature_range);
    let mut items: Vec<Value> = Vec::new();
    for watts in [battery.power_limit_min_w, battery.power_limit_max_w]
        .into_iter()
        .flatten()
    {
        let item = values::unit_with_range(vocabulary::WATT, watts, range.clone());
        if !items.contains(&item) {
            items.push(item);
        }
    }
    draft.put(
        PUB,
        "powerLimit",
        (!items.is_empty()).then_some(Value::Array(items)),
        "no power limit is recorded",
    );
}

/// `separateCollectionSymbol` is asserted only where marking information is
/// recorded: the marking the article requires is the symbol, and the model states
/// its presence as `true`.
fn separate_collection(battery: &BatteryData) -> Option<Value> {
    battery
        .marking_information
        .as_deref()
        .map(str::trim)
        .filter(|marking| !marking.is_empty())
        .map(|_| Value::Bool(true))
}

/// The public elements that differ by subgroup. The EV subgroup alone has the
/// exhaustion threshold; the cycle-life elements are public in all three.
fn subgroup_elements(draft: &mut Draft, battery: &BatteryData, subgroup: Subgroup) {
    if subgroup == Subgroup::Evb {
        draft.put(
            PUB,
            "capacityExhaustionThreshold",
            battery
                .capacity_threshold_for_exhaustion_pct
                .map(|pct| values::unit(vocabulary::PERCENT, pct)),
            "the capacity threshold for exhaustion is not recorded",
        );
    }
    draft.put(
        PUB,
        "cycleLifeChargeCRate",
        battery
            .cycle_life_test_c_rate
            .map(|rate| values::unit(vocabulary::RECIPROCAL_HOUR, rate)),
        "the C-rate of the cycle-life test is not recorded",
    );
    draft.omit(PUB, "cycleLifeReferenceTest", NO_LANGUAGE);
    draft.put(
        PUB,
        "expectedLifetimeCycles",
        battery.expected_lifetime_cycles.map(|cycles| json!(cycles)),
        "the expected lifetime in cycles is not recorded",
    );
    draft.put(
        PUB,
        "initialRoundTripEnergyEfficiency",
        battery
            .initial_round_trip_efficiency_pct
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        "the initial round-trip energy efficiency is not recorded",
    );
    draft.put(
        PUB,
        "roundTripEfficiencyAtHalfCycleLife",
        battery
            .round_trip_efficiency_at_half_cycle_life_pct
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        "the round-trip energy efficiency at half cycle life is not recorded",
    );
}
