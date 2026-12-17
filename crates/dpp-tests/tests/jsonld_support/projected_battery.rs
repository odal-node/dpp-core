//! The battery passports the Commission projection is judged on: one per subgroup, each
//! carrying every field core holds for a battery.
//!
//! The values are plausible for a made-up battery, not a real product's. They exist to
//! reach every mapping the projection makes, so the oracle judges each element once.

use dpp_domain::{
    BatteryData, FacilitySnapshot, OperatorRole, Passport, PassportStatus, ProductGroup,
    ProductGroupData, ResponsibilityBasis, ResponsibleOperatorSnapshot,
};
use dpp_tests::fixtures::{base_passport, make_operator};
use serde_json::{Value, json};

/// A published battery passport of `category` (`ev`, `industrial` or `lmt`).
pub fn passport(category: &str) -> Passport {
    let mut passport = base_passport(
        ProductGroup::Battery,
        ProductGroupData::Battery(Box::new(battery(category))),
        "2.12.0",
    );
    passport.status = PassportStatus::Published;
    passport.serial_number = Some("SN-0001".into());
    // The three specifications the subgroup's documents are judged against,
    // recorded as a passport records them.
    let subgroup = match category {
        "ev" => "evb",
        "industrial" => "ind",
        _ => "lmt",
    };
    passport.content_specifications = vec![
        "https://repository.product-passport.ec.europa.eu/core/1.0.0".into(),
        "https://repository.product-passport.ec.europa.eu/product/batteries/1.0.0".into(),
        format!(
            "https://repository.product-passport.ec.europa.eu/product/batteries/subgroup/{subgroup}/1.0.0"
        ),
    ];
    passport.manufacturer.registered_trade_name = Some("ExampleCell".into());
    passport.manufacturer.registered_trade_mark = Some("EXAMPLECELL".into());
    // The place of manufacture is read from the facility's own town and region.
    passport.facility = Some(FacilitySnapshot {
        scheme: "national".into(),
        value: "FAC-ES-001".into(),
        name: "Example Cell Works plant".into(),
        country: "ES".into(),
        address: Some("1 Example Road, 00000 Testville".into()),
        locality: Some("Zaragoza".into()),
        region: Some("Aragon".into()),
        identifier: None,
    });
    passport.manufacturer.electronic_address = Some("info@example.com".into());
    // The web and e-mail members are read from their own fields; the electronic
    // address is only the fallback for a document that states neither.
    passport.manufacturer.website = Some("https://example.com".into());
    passport.manufacturer.email = Some("info@example.com".into());
    passport.manufacturer.telephone = Some("+34 976 000000".into());
    passport.responsible_operator = Some(ResponsibleOperatorSnapshot {
        operator: make_operator(
            "did:web:cells.example.com",
            "Example Cell Works Ltd.",
            OperatorRole::Manufacturer,
            "ES",
        ),
        basis: ResponsibilityBasis::MarketSurveillanceArt4,
    });
    passport
}

/// A complete battery of `category`, in core's battery shape.
fn battery(category: &str) -> BatteryData {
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
            // conversion are both exercised.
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
        "commercialWarrantyPeriodMonths": 24,
        "internalCellResistanceMohm": 0.9,
        "internalPackResistanceMohm": 45.0
    });
    merge(
        &mut value,
        json!({
            "markingInformation": "Crossed-out wheeled bin symbol; Li-ion marking",
            "hazardSymbol": "cadmium",
            "euDeclarationOfConformity": "https://example.com/docs/eu-doc-0001.pdf",
            "wasteBatteryInformation": "Return spent batteries to a collection point.",
            "renewableContentPct": 12.5,
            "hazardousSubstances": [
                { "name": "Lithium" },
                { "name": "Electrolyte solvent" }
            ],
            "usableExtinguishingAgent": "Dry powder for small fires",
            "criticalRawMaterials": [
                { "name": "lithium" },
                { "name": "natural graphite" }
            ],
            "componentPartNumbers": ["PN-1001"],
            "sparePartsContacts": "spares@example.com",
            "safetyMeasures": "Store damaged units in a dry container.",
            "testReportResults": "Passed the reference test set",
            "disassemblyInstructionsUrl": "https://example.com/docs/dismantling-0001",
            "cathodeMaterial": [{ "name": "LFP", "weightPct": 32.0 }]
        }),
    );
    // The v2.12.0 keys, beside the earlier ones they supersede or stand beside.
    merge(
        &mut value,
        json!({
            "euDeclarationOfConformityDocument": {
                "url": "https://example.com/docs/eu-doc-0001.pdf",
                "mediaType": "application/pdf",
                "title": "EU declaration of conformity file",
                "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
            },
            "dismantlingInformationDocument": [{
                "url": "https://example.com/docs/dismantling-0001",
                "mediaType": "application/pdf",
                "title": "Dismantling document",
                "language": "en-IE",
                "integrity": "sha384-OLBgp1GsljhM2TJ+sbHjaiH9txEUvgdDTAzHv2P24donTt6/529l+9Ua0vFImLlb"
            }],
            "sparePartsDocument": [{
                "url": "https://example.com/docs/spare-parts-0001",
                "mediaType": "application/pdf",
                "title": "Spare part replacements"
            }],
            "safetyMeasuresDocument": [{
                "url": "https://example.com/docs/safety-0001",
                "mediaType": "application/pdf",
                "title": "Safety measures document"
            }],
            "testReportDocument": [{
                "url": "https://example.com/docs/test-report-0001",
                "mediaType": "application/pdf",
                "title": "Compliance test report"
            }],
            // Each text is stated by language. The Commission's shapes allow one language for each
            // of these ten items, for the detailed composition and for the not-in-use range's test,
            // and any number for the extinguishing agent, so only that one is stated twice.
            "wasteBatteryManagement": {
                "endUserRoleInWastePrevention": { "en-IE": "Avoid mechanical damage and follow the usage instructions." },
                "endUserRoleInSeparateCollection": { "en-IE": "Do not dispose of batteries as unsorted municipal waste." },
                "separateCollectionPoints": { "en-IE": "Municipal collection points." },
                "takeBackCollectionPoints": { "en-IE": "Retailers that sell batteries." },
                "preparationForReuseFacilities": { "en-IE": "Authorised refurbishers." },
                "preparationForRepurposingFacilities": { "en-IE": "Authorised repurposers." },
                "wasteBatteryTreatmentFacilities": { "en-IE": "Authorised treatment plants." },
                "wasteBatterySafetyInstructions": { "en-IE": "Isolate damaged units in a dry container." },
                "batteryLabelSymbolMeaning": { "en-IE": "The crossed-out bin means separate collection." },
                "batterySubstancesImpact": { "en-IE": "Lithium compounds can harm waters if released." }
            },
            "chemicalSymbols": ["cadmium", "lead"],
            "detailedComposition": {
                "en-IE": "Cathode: LiFePO4; anode: graphite; electrolyte: LiPF6 in organic carbonates"
            },
            "extinguishingAgent": {
                "en-IE": "Dry powder for small fires",
                "de-DE": "Trockenpulver für kleine Brände"
            },
            "cycleLifeReferenceTest": { "en-IE": "IEC 62660-1, 1 C charge at 25 C" },
            "notInUseTemperatureRangeTest": { "en-IE": "IEC 62660-1, storage" }
        }),
    );
    // The model-level values, the footprint declaration, a range for each voltage and the
    // statement about the symbol, beside the keys they stand next to. The declaration is
    // built here and not through a publish gate, which bars it today.
    merge(
        &mut value,
        json!({
            "cycleLifeDischargeCRate": 0.5,
            "batteryProductNumber": "PN-4680-LFP",
            "batteryOtherIdentificationElement": "Cell format B",
            "certifiedUsableEnergyKwh": 0.31,
            "powerToEnergyRatioWPerWh": 2.5,
            "initialSelfDischargeRate": { "value": 1.2, "unit": "percentPerMonth" },
            "dueDiligenceAssurances": [
                {
                    "url": "https://example.com/docs/assurance-a.pdf",
                    "mediaType": "application/pdf",
                    "title": "Third-party assurance A"
                },
                { "url": "https://example.com/docs/assurance-b.pdf", "mediaType": "application/pdf" }
            ],
            "minimalVoltageTemperatureRange": { "minC": -10.0, "maxC": 40.0 },
            "nominalVoltageTemperatureRange": { "minC": 5.0, "maxC": 35.0 },
            "maximumVoltageTemperatureRange": { "minC": 10.0, "maxC": 30.0 },
            "separateCollectionSymbolApplied": true,
            "carbonFootprintDeclaration": {
                "carbonFootprintKgCo2ePerKwh": 52.4,
                "lifeCycleStagesKgCo2ePerKwh": {
                    "rawMaterialAcquisitionAndPreProcessing": 30.1,
                    "mainProductProduction": 15.0,
                    "distribution": 2.3,
                    "endOfLifeAndRecycling": 5.0
                },
                "euDeclarationOfConformityNumber": "EU-DOC-2026-0042",
                "publicStudyDocument": {
                    "url": "https://example.com/docs/footprint-study.pdf",
                    "mediaType": "application/pdf"
                },
                "review": {
                    "reviewType": "accreditedThirdPartyReview",
                    "reviewDate": "2026-11-30",
                    "verifierName": "Example Notified Body",
                    "reportDocument": {
                        "url": "https://example.com/docs/footprint-review.pdf",
                        "mediaType": "application/pdf"
                    }
                },
                "backgroundDatabase": "Example EF-compliant background database",
                "manufacturingPlantIdentifier": { "scheme": "gs1", "ai": "414", "gln": "4012345000009" },
                "performanceClass": "B",
                "performanceClassRulesetId": "example-classes",
                "performanceClassRulesetVersion": "0.0.0-test"
            }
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
            "expectedLifetime": {
                "putIntoServiceDate": "2026-04-01",
                "energyThroughputKwh": 1250.0,
                "capacityThroughputAh": 9000.0,
                "harmfulEvents": {
                    "deepDischargeEvents": 1,
                    "hoursInExtremeTemperature": 12.0,
                    "hoursChargingInExtremeTemperature": 2.0,
                    "hoursAboveTemperatureRange": 8.0,
                    "hoursBelowTemperatureRange": 4.0,
                    "hoursChargingAboveTemperatureRange": 1.5,
                    "hoursChargingBelowTemperatureRange": 0.5,
                    "overchargeEvents": 2
                },
                "fullEquivalentCycles": 850.0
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
    serde_json::from_value(value).expect("the battery is in core's shape")
}

fn merge(into: &mut Value, more: Value) {
    if let (Value::Object(into), Value::Object(more)) = (into, more) {
        into.extend(more);
    }
}
