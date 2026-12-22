//! Battery passports the projection tests start from.

use chrono::{TimeZone, Utc};
use dpp_domain::{
    BatteryData, ManufacturerInfo, OperatorRole, Passport, PassportId, PassportStatus,
    ProductGroup, ProductGroupData, ResponsibilityBasis, ResponsibleOperator,
    ResponsibleOperatorSnapshot,
};
use serde_json::{Value, json};

use crate::semantic::Subgroup;

/// A complete battery of `category` (`ev`, `industrial` or `lmt`), with every field
/// core holds set to a value of its type. The state-of-health set follows the
/// category: the electric-vehicle set for `ev`, the stationary or light-means set
/// for the others.
pub(super) fn battery(category: &str) -> BatteryData {
    let health = if category == "ev" {
        json!({ "parameterSet": "electricVehicle", "socePct": 92.5 })
    } else {
        json!({
            "parameterSet": "stationaryOrLmt",
            "remainingCapacityPct": 91.0,
            "remainingCapacityAh": 88.5,
            "remainingPowerCapabilityPct": 88.0,
            "remainingPowerCapabilityW": 3100.0,
            "remainingRoundTripEfficiencyPct": 90.0,
            "selfDischargeRatePctPerMonth": 1.2,
            // The later rate first and in the other unit, so that the order and the
            // conversion are both seen.
            "selfDischargeRateSeries": [
                { "recordedAt": "2026-09-01T08:30:00Z", "value": 10.5, "unit": "percentPerYear" },
                { "recordedAt": "2026-03-01T08:30:00Z", "value": 0.75, "unit": "percentPerMonth" }
            ],
            "ohmicResistanceMohm": 12.0
        })
    };
    // Built in parts and merged: one literal this size exceeds the macro's recursion limit.
    let mut value = json!({
        "productIdentifier": { "scheme": "gs1", "gtin": "09506000134352" },
        "batteryChemistry": "LFP",
        "batteryType": category,
        "nominalVoltageV": 3.2,
        "nominalCapacityAh": 100.0,
        "batteryWeightKg": 12.5,
        "batteryModelId": "IC-75-LFP",
        "manufacturingDate": "2026-03-15T10:00:00Z",
        "manufacturingPlace": "ES:Zaragoza",
        "batteryStatus": "original",
        "expectedLifetimeCycles": 3000,
        "expectedLifetimeReferenceTest": "IEC 62660-1, 1 C charge at 25 C",
        "initialRoundTripEfficiencyPct": 95.0,
        "roundTripEfficiencyAtHalfCycleLifePct": 93.0,
        "cycleLifeTestCRate": 1.0,
        "cycleLifeDischargeCRate": 0.5,
        "capacityThresholdForExhaustionPct": 70.0,
        "minimalVoltageV": 2.5,
        "maximumVoltageV": 3.65,
        "voltageTemperatureRange": { "minC": 0.0, "maxC": 45.0 },
        "originalPowerCapabilityW": 350.0,
        "powerLimitMinW": 0.0,
        "powerLimitMaxW": 700.0,
        "powerTemperatureRange": { "minC": -10.0, "maxC": 55.0 },
        "notInUseTemperatureRange": { "minC": -20.0, "maxC": 45.0 },
        "notInUseTemperatureReferenceTest": "IEC 62660-1, storage",
        "notInUseTemperatureRangeTest": { "en-IE": "IEC 62660-1, storage" },
        "cycleLifeReferenceTest": { "en-IE": "IEC 62660-1, 1 C charge at 25 C" },
        "commercialWarrantyPeriodMonths": 24,
        "internalCellResistanceMohm": 0.9,
        "internalPackResistanceMohm": 45.0,
    });
    merge(
        &mut value,
        json!({
            "markingInformation": "Crossed-out wheeled bin symbol; Li-ion marking",
            "separateCollectionSymbolApplied": true,
            "hazardSymbol": "cadmium",
            "euDeclarationOfConformity": "https://example.com/docs/eu-doc-0001.pdf",
            "wasteBatteryInformation": "Return spent batteries to a collection point.",
        }),
    );
    merge(
        &mut value,
        json!({
            "renewableContentPct": 12.5,
            "hazardousSubstances": [
                { "name": "Lithium" },
                { "name": "Lithium" },
                { "name": "Electrolyte solvent" }
            ],
            "usableExtinguishingAgent": "Dry powder for small fires",
            "extinguishingAgent": { "en-IE": "Dry powder for small fires" },
            "detailedComposition": { "en-IE": "LiFePO4 cathode, graphite anode, LiPF6 electrolyte" },
            "criticalRawMaterials": [
                { "name": "lithium" },
                { "name": "natural graphite" }
            ],
            "componentPartNumbers": ["PN-1001"],
            "sparePartsContacts": "spares@example.com",
            "safetyMeasures": "Store damaged units in a dry container.",
            "testReportResults": "Passed the reference test set",
            "disassemblyInstructionsUrl": "https://example.com/docs/dismantling-0001",
            "cathodeMaterial": [{ "name": "LFP", "weightPct": 32.0 }],
        }),
    );
    merge(
        &mut value,
        json!({
            "dynamicPerformance": {
                "ratedCapacityAh": 98.0,
                "capacityFadePct": 4.0,
                "powerW": 340.0,
                "powerFadePct": 6.0,
                "internalResistanceMohm": 1.1,
                "internalResistanceIncreasePct": 12.0,
                "roundTripEfficiencyPct": 94.0,
                "roundTripEfficiencyFadePct": 1.1,
                "expectedLifetimeCycles": 2800,
                "expectedLifetimeYears": 8,
                "remainingUsableEnergyKwh": 61.5
            },
            "usageHistory": {
                "chargeDischargeCycles": 412,
                "chargingCycles": 420,
                "dischargingCycles": 409,
                "negativeEvents": ["None recorded"],
                "negativeEventsDescription": { "en-IE": "None recorded" },
                "operatingConditions": [
                    { "recordedAt": "2026-06-01T00:00:00Z", "temperatureC": 21.5 }
                ],
                "stateOfCharge": [
                    { "recordedAt": "2026-06-01T00:00:00Z", "stateOfChargePct": 80.0 }
                ],
                "temperatureHistogram": {
                    "rangeUnit": "celsius",
                    "valueUnit": "hours",
                    "bins": [
                        { "lowerBound": -20.0, "upperBound": 0.0, "value": 12.5 },
                        { "lowerBound": 0.0, "upperBound": 60.0, "value": 4410.25 }
                    ]
                },
                "stateOfChargeHistogram": {
                    "rangeUnit": "percent",
                    "valueUnit": "percent",
                    "bins": [
                        { "lowerBound": 0.0, "upperBound": 50.0, "value": 35.0 },
                        { "lowerBound": 50.0, "upperBound": 100.0, "value": 65.0 }
                    ]
                }
            },
            "stateOfHealth": health
        }),
    );
    serde_json::from_value(value).expect("the fixture is a battery")
}

/// Add the members of `more` to the battery JSON `into`.
fn merge(into: &mut Value, more: Value) {
    if let (Value::Object(into), Value::Object(more)) = (into, more) {
        into.extend(more);
    }
}

/// A published battery passport of `category`, with a responsible operator, a
/// granularity of item, and every envelope field the projection reads.
pub(super) fn passport(category: &str) -> Passport {
    passport_with(battery(category))
}

/// [`passport`], around the given battery data.
pub(super) fn passport_with(data: BatteryData) -> Passport {
    let content_specifications = Subgroup::of(&data.battery_type)
        .map(|subgroup| specifications(subgroup.key()))
        .unwrap_or_default();
    let now = Utc.with_ymd_and_hms(2026, 6, 2, 9, 30, 0).unwrap();
    Passport {
        id: PassportId::new(),
        batch_id: Some("BATCH-2026-03-A".into()),
        serial_number: Some("SN-0001".into()),
        product_name: "Industrial storage battery".into(),
        product_group: ProductGroup::Battery,
        applicable_instruments: Vec::new(),
        content_specifications,
        granularity: Some(dpp_domain::Granularity::Item),
        manufacturer: ManufacturerInfo {
            name: "Example Cell Works Ltd.".into(),
            address: "1 Example Road, 00000 Testville".into(),
            country: Some("ES".into()),
            did_web_url: None,
            registered_trade_name: Some("ExampleCell".into()),
            registered_trade_mark: Some("EXAMPLECELL".into()),
            identifier: None,
            electronic_address: Some("info@example.com".into()),
            website: None,
            email: None,
            telephone: None,
        },
        materials: Vec::new(),
        co2e_per_unit: None,
        repairability_score: None,
        compliance_result: None,
        lint_result: None,
        product_group_data: Some(ProductGroupData::Battery(Box::new(data))),
        status: PassportStatus::Published,
        qr_code_url: None,
        carrier_serial: None,
        jws_signature: None,
        public_jws_signature: None,
        disclosure_signatures: Default::default(),
        personal_data: Default::default(),
        created_at: now,
        updated_at: now,
        published_at: Some(now),
        placed_on_market_date: None,
        schema_version: "2.12.0".into(),
        retention_locked: false,
        version: 1,
        supersedes_id: None,
        derived_from: Vec::new(),
        component_refs: Vec::new(),
        life_status: None,
        retention_until: None,
        product_id: None,
        commodity_code: None,
        operator_identifier: None,
        responsible_operator: Some(responsible_operator()),
        facility: None,
        seal: None,
        left_out: Default::default(),
    }
}

/// The three specification identifiers a battery of `subgroup` (`evb`, `ind` or
/// `lmt`) follows, one per level, as a passport records them.
pub(super) fn specifications(subgroup: &str) -> Vec<String> {
    let root = "https://repository.product-passport.ec.europa.eu";
    vec![
        format!("{root}/core/1.0.0"),
        format!("{root}/product/batteries/1.0.0"),
        format!("{root}/product/batteries/subgroup/{subgroup}/1.0.0"),
    ]
}

fn responsible_operator() -> ResponsibleOperatorSnapshot {
    ResponsibleOperatorSnapshot {
        operator: ResponsibleOperator {
            did: "did:web:cells.example.com".into(),
            name: "Example Cell Works Ltd.".into(),
            role: OperatorRole::Manufacturer,
            eu_operator_id: None,
            eu_operator_id_scheme: None,
            identifier: None,
            country: "ES".into(),
            registered_trade_name: None,
            postal_address: Some("1 Example Road, 00000 Testville".into()),
            electronic_address: Some("compliance@example.com".into()),
        },
        basis: ResponsibilityBasis::MarketSurveillanceArt4,
    }
}

/// Set one field of the battery JSON and read the battery back, for the tests that
/// change a single input.
pub(super) fn with_field(category: &str, field: &str, value: Value) -> BatteryData {
    let mut object = serde_json::to_value(battery(category)).expect("a battery serialises");
    object
        .as_object_mut()
        .expect("a battery is an object")
        .insert(field.to_owned(), value);
    serde_json::from_value(object).expect("the battery with the field reads back")
}

/// Set several fields of the battery JSON at once and read the battery back.
pub(super) fn with_fields(category: &str, fields: Value) -> BatteryData {
    let mut object = serde_json::to_value(battery(category)).expect("a battery serialises");
    let target = object.as_object_mut().expect("a battery is an object");
    for (field, value) in fields.as_object().expect("the fields are an object") {
        target.insert(field.clone(), value.clone());
    }
    serde_json::from_value(object).expect("the battery with the fields reads back")
}
