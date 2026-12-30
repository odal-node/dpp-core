//! End-to-end integration test: Battery DPP lifecycle.
//!
//! The battery passport is the highest-stakes product group — mandatory from
//! 18 Feb 2027 under the EU Battery Regulation (2023/1542), Annex XIII. This
//! test mirrors `textile_end_to_end.rs` for battery and exercises the full
//! lifecycle across multiple dpp-core crates:
//!
//! 1. Create a Passport with fully-populated BatteryData (dpp-domain)
//! 2. Serialise / deserialise the full passport round-trip
//! 3. Map the passport to the AAS shell + submodels (dpp-digital-link::aas)
//! 4. Parse a GS1 Digital Link for the battery (dpp-digital-link)
//! 5. Issue a Verifiable Credential for a recycler (dpp-crypto)
//! 6. Verify the credential and filter by what its holder may read (dpp-crypto)
//! 7. Filter product group data by classes through the one access filter (dpp-domain)

use chrono::Utc;
use dpp_aas::AssetIdentity;
use dpp_aas::build_aas_from_passport;
use dpp_digital_link::DigitalLink;
use dpp_domain::access::{
    DocumentScope, ProductGroupAccessPolicy, filter_by_classes_in_scope, redact_passport,
};
use dpp_domain::identifier::ProductIdentifier;
use dpp_domain::product_group::CriticalRawMaterial;
use dpp_domain::{
    BatteryChemistry, BatteryData, BatteryType, CarbonFootprint, CarbonFootprintClass,
    ChemicalSymbols, DisclosureSet, DocumentList, DocumentReference, Gtin, HazardSymbol,
    LocalizedText, ManufacturerInfo, MaterialComposition, MaterialEntry, Passport, ProductGroup,
    ProductGroupData, RepairabilityScore, run_lint_pack,
};
use dpp_tests::fixtures::{base_passport, every_role, make_subject};
use dpp_vc::credential::{
    CredentialBuilder, CredentialRole, DppCredentialSubject, VerificationResult,
    verify_credential_claims,
};

/// The identity a projection is asked for: the passport's own where it has
/// one, a caller-chosen key where it does not.
///
/// 🚨 The `None` arm is not a fixture defect. An unsold-goods report covers a
/// financial year across many products and identifies no single one, and an
/// unmodelled product group is reduced to its discriminant before any mapper
/// runs. Both reach here with no identifier, and both need the caller to say
/// what the asset is instead.
fn identity_of(p: &Passport) -> AssetIdentity<'_> {
    AssetIdentity::from_passport(p).unwrap_or(AssetIdentity::Named {
        name: "assetKey",
        value: "urn:odal-node:test-asset:1",
    })
}

/// The canonical valid GTIN-14 used throughout the test suite.
const VALID_GTIN: &str = "09506000134352";

/// Build a realistic, fully-populated battery passport. Every `Option` field is
/// `Some` so the AAS mapper and redaction paths exercise all of their branches.
fn make_battery_passport() -> Passport {
    let now = Utc::now();
    Passport {
        batch_id: Some("LOT-2027-B-0917".into()),
        serial_number: None,
        product_name: "PowerCell EV Module 4680".into(),
        manufacturer: ManufacturerInfo {
            name: "Volt Dynamics GmbH".into(),
            address: "Industriestraße 7, 80807 München, DE".into(),
            country: Some("DE".into()),
            did_web_url: Some("https://voltdynamics.example.com/.well-known/did.json".into()),
            registered_trade_mark: None,
            identifier: None,
            registered_trade_name: None,
            electronic_address: None,
            website: None,
            email: None,
            telephone: None,
        },
        materials: vec![
            MaterialEntry {
                name: "Lithium Iron Phosphate".into(),
                weight_kg: 12.4,
                recycled_pct: Some(15.0),
                country_of_origin: Some("CN".into()),
            },
            MaterialEntry {
                name: "Graphite".into(),
                weight_kg: 3.1,
                recycled_pct: Some(8.0),
                country_of_origin: Some("MZ".into()),
            },
        ],
        co2e_per_unit: Some(CarbonFootprint::from_kg(73.2)),
        repairability_score: Some(RepairabilityScore::from_scalar(4.5)),
        created_at: now,
        updated_at: now,
        ..base_passport(
            ProductGroup::Battery,
            ProductGroupData::Battery(Box::new(BatteryData {
                product_identifier: ProductIdentifier::gs1(Gtin::parse(VALID_GTIN).unwrap()),
                battery_chemistry: BatteryChemistry::Lfp,
                nominal_voltage_v: 3.2,
                nominal_capacity_ah: 100.0,
                expected_lifetime_cycles: Some(6000),
                co2e_per_unit_kg: Some(73.2),
                recycled_content_cobalt_pct: Some(12.0),
                recycled_content_lithium_pct: Some(6.0),
                recycled_content_nickel_pct: Some(9.0),
                state_of_health_pct: Some(100.0),
                state_of_health: None,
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
                dynamic_performance: Some(Box::new(
                    serde_json::from_value(serde_json::json!({
                        "ratedCapacityAh": 98.0,
                        "expectedLifetimeCycles": 2800,
                        "remainingUsableEnergyKwh": 61.5
                    }))
                    .expect("the dynamic performance"),
                )),
                battery_status: None,
                usage_history: Some(Box::new(
                    serde_json::from_value(serde_json::json!({
                        "chargeDischargeCycles": 120,
                        "chargingCycles": 125,
                        "dischargingCycles": 118,
                        "negativeEvents": [],
                        "operatingConditions": [
                            { "recordedAt": "2026-06-01T00:00:00Z", "temperatureC": 22.0 }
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
                    }))
                    .expect("the usage history"),
                )),
                due_diligence_operator_scope: None,
                eu_declaration_of_conformity_document: Some(document("declaration-of-conformity")),
                dismantling_information_document: Some(documents("dismantling")),
                spare_parts_document: Some(documents("spare-parts")),
                safety_measures_document: Some(documents("safety-measures")),
                test_report_document: Some(documents("test-report")),
                // The block is non-exhaustive, so it is read from its wire form.
                waste_battery_management: Some(
                    serde_json::from_value(serde_json::json!({
                        "endUserRoleInWastePrevention": { "en-IE": "Use the battery as the manual says." },
                        "separateCollectionPoints": { "en-IE": "Municipal collection points." }
                    }))
                    .expect("the waste items"),
                ),
                chemical_symbols: Some(
                    ChemicalSymbols::new(vec![HazardSymbol::Cadmium, HazardSymbol::Lead])
                        .expect("two different symbols"),
                ),
                detailed_composition: Some(
                    LocalizedText::new([(
                        "en-IE",
                        "LiFePO4 cathode, graphite anode, LiPF6 electrolyte",
                    )])
                    .expect("a text"),
                ),
                extinguishing_agent: None,
                cycle_life_reference_test: None,
                not_in_use_temperature_range_test: None,
                // The blocks are non-exhaustive or carry validated members, so they are read
                // from their wire forms.
                expected_lifetime: Some(Box::new(
                    serde_json::from_value(serde_json::json!({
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
                    }))
                    .expect("the expected lifetime"),
                )),
                recycled_content_reporting_year: None,
                rated_capacity_kwh: Some(0.32),
                carbon_footprint_class: Some(CarbonFootprintClass::new("B").expect("valid label")),
                carbon_footprint_class_ruleset_id: Some("test-cfb-classes".into()),
                carbon_footprint_class_ruleset_version: Some("0.0.0-test".into()),
                due_diligence_url: Some("https://voltdynamics.example.com/due-diligence".into()),
                cathode_material: Some(vec![MaterialComposition {
                    name: "LiFePO4".into(),
                    weight_pct: 90.0,
                    cas_number: Some("15365-14-7".into()),
                }]),
                anode_material: Some(vec![MaterialComposition {
                    name: "graphite".into(),
                    weight_pct: 95.0,
                    cas_number: Some("7782-42-5".into()),
                }]),
                electrolyte_material: Some(vec![MaterialComposition {
                    name: "LiPF6".into(),
                    weight_pct: 12.0,
                    cas_number: Some("21324-40-3".into()),
                }]),
                critical_raw_materials: Some(vec![CriticalRawMaterial {
                    name: "lithium".into(),
                    cas_number: Some("7439-93-2".into()),
                    weight_grams: Some(820.0),
                    country_of_origin: Some("AU".into()),
                }]),
                disassembly_instructions_url: Some(
                    "https://voltdynamics.example.com/disassembly".into(),
                ),
                soh_methodology: Some("IEC 62660-1:2018".into()),
                operating_temp_min_c: Some(-20.0),
                operating_temp_max_c: Some(60.0),
                rated_energy_wh: Some(320.0),
                recycled_content_lead_pct: Some(0.0),
                battery_weight_kg: Some(15.5),
                battery_type: BatteryType::Ev,
                initial_round_trip_efficiency_pct: None,
                round_trip_efficiency_at_half_cycle_life_pct: Some(94.5),
                round_trip_efficiency_pct: None,
                internal_resistance_mohm: None,
                internal_cell_resistance_mohm: Some(0.8),
                internal_pack_resistance_mohm: None,
                placed_on_market_date: chrono::NaiveDate::from_ymd_opt(2026, 3, 15),
                manufacturing_date: Some(now),
                manufacturing_place: Some("DE:München".into()),
                battery_model_id: Some("VD-4680-LFP".into()),
                battery_passport_number: Some("b6c2f0a1-0000-4000-8000-000000000001".into()),
                // The model-level values of v2.12.0. The rate and the assurances are built
                // from their wire forms: the rate is non-exhaustive and the list is checked.
                cycle_life_discharge_c_rate: Some(0.5),
                battery_product_number: Some("VD-4680-LFP-PN".into()),
                battery_other_identification_element: Some("Cell format 4680, series B".into()),
                certified_usable_energy_kwh: Some(0.31),
                power_to_energy_ratio_w_per_wh: Some(2.5),
                initial_self_discharge_rate: Some(
                    serde_json::from_value(serde_json::json!({
                        "value": 1.2,
                        "unit": "percentPerMonth"
                    }))
                    .expect("the self-discharge rate"),
                ),
                due_diligence_assurances: Some(
                    serde_json::from_value(serde_json::json!([
                        {
                            "url": "https://voltdynamics.example.com/docs/assurance-a.pdf",
                            "mediaType": "application/pdf"
                        },
                        {
                            "url": "https://voltdynamics.example.com/docs/assurance-b.pdf",
                            "mediaType": "application/pdf"
                        }
                    ]))
                    .expect("the assurances"),
                ),
                // The declaration is read from its wire form, as it is a draft's
                // statement: a published passport may not state it yet.
                carbon_footprint_declaration: Some(
                    serde_json::from_value(serde_json::json!({
                        "carbonFootprintKgCo2ePerKwh": 52.4,
                        "lifeCycleStagesKgCo2ePerKwh": {
                            "rawMaterialAcquisitionAndPreProcessing": 30.1,
                            "mainProductProduction": 15.0,
                            "distribution": 2.3,
                            "endOfLifeAndRecycling": 5.0
                        },
                        "euDeclarationOfConformityNumber": "EU-DOC-2027-0042",
                        "publicStudyDocument": {
                            "url": "https://voltdynamics.example.com/docs/footprint-study.pdf",
                            "mediaType": "application/pdf"
                        },
                        "review": {
                            "reviewType": "accreditedThirdPartyReview",
                            "reviewDate": "2026-11-30",
                            "verifierName": "Example Notified Body"
                        },
                        "backgroundDatabase": "Example EF-compliant background database",
                        "manufacturingPlantIdentifier": {
                            "scheme": "gs1",
                            "ai": "414",
                            "gln": "4012345000009"
                        },
                        "performanceClass": "B",
                        "performanceClassRulesetId": "test-cfb-classes",
                        "performanceClassRulesetVersion": "0.0.0-test"
                    }))
                    .expect("the carbon footprint declaration"),
                ),
                minimal_voltage_temperature_range: Some(
                    serde_json::from_value(serde_json::json!({ "minC": -10.0, "maxC": 40.0 }))
                        .expect("a range"),
                ),
                nominal_voltage_temperature_range: Some(
                    serde_json::from_value(serde_json::json!({ "minC": 0.0, "maxC": 35.0 }))
                        .expect("a range"),
                ),
                maximum_voltage_temperature_range: Some(
                    serde_json::from_value(serde_json::json!({ "minC": 10.0, "maxC": 45.0 }))
                        .expect("a range"),
                ),
                separate_collection_symbol_applied: Some(true),
            })),
            "2.0.0",
        )
    }
}

/// A typed reference to `https://voltdynamics.example.com/docs/<name>.pdf`.
fn document(name: &str) -> DocumentReference {
    DocumentReference::new(
        format!("https://voltdynamics.example.com/docs/{name}.pdf"),
        "application/pdf",
        None,
        None,
    )
    .expect("a valid document reference")
}

/// A list of one typed reference to `https://voltdynamics.example.com/docs/<name>.pdf`.
fn documents(name: &str) -> DocumentList {
    DocumentList::new(vec![document(name)]).expect("one valid reference")
}

#[test]
fn battery_passport_serialisation_round_trip() {
    let passport = make_battery_passport();
    let json = serde_json::to_value(&passport).unwrap();
    let back: Passport = serde_json::from_value(json).unwrap();

    assert_eq!(back.id, passport.id);
    assert_eq!(back.product_name, "PowerCell EV Module 4680");
    assert_eq!(back.product_group, ProductGroup::Battery);
    // Compared against the source rather than a literal: this asserts the
    // round trip, and the fixture now takes its version from the catalog.
    assert_eq!(back.schema_version, passport.schema_version);

    if let Some(ProductGroupData::Battery(bd)) = &back.product_group_data {
        assert_eq!(bd.battery_chemistry, BatteryChemistry::Lfp);
        assert_eq!(bd.expected_lifetime_cycles, Some(6000));
        assert_eq!(bd.battery_type, BatteryType::Ev);
        assert_eq!(
            bd.chemical_symbols.as_ref().map(ChemicalSymbols::as_slice),
            Some([HazardSymbol::Cadmium, HazardSymbol::Lead].as_slice())
        );
        assert_eq!(
            bd.test_report_document
                .as_ref()
                .and_then(|list| list.as_slice().first())
                .map(DocumentReference::media_type),
            Some("application/pdf")
        );
        assert_eq!(bd.cathode_material.as_ref().unwrap().len(), 1);
        assert_eq!(bd.critical_raw_materials.as_ref().unwrap().len(), 1);
        assert_eq!(
            bd.product_identifier.gtin().map(Gtin::as_str),
            Some(VALID_GTIN)
        );
    } else {
        panic!("expected BatteryData after round-trip");
    }
}

#[test]
fn battery_passport_maps_to_aas_shell() {
    let passport = make_battery_passport();
    let (shell, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("masking");

    // Shell wiring: GTIN becomes the global asset id, and the passport id is a
    // specific asset id.
    //
    // So is the batch, at this audience — **because this is a battery**. The
    // projection applies the same passport-level classes the JSON view does,
    // and `batchId`, `Restricted` by default, is opened by the battery schema:
    // Art. 38(6) of Regulation (EU) 2023/1542 makes the batch or serial number
    // identifying information, and Annex XIII point 1(a) makes it public. A
    // product group without that opening keeps it off the public shell.
    assert!(shell.asset_information.global_asset_id.contains(VALID_GTIN));
    assert!(
        shell
            .asset_information
            .specific_asset_ids
            .iter()
            .any(|a| a.name == "batchId")
    );

    // Five core submodels + one battery product group submodel.
    assert_eq!(submodels.len(), 6);
    assert_eq!(shell.submodels.len(), 6);

    let battery = submodels
        .iter()
        .find(|s| s.id_short == "BatteryTechnicalData")
        .expect("battery product_group submodel present");

    // Fully-populated battery has the 6 mandatory + many optional elements.
    assert!(
        battery.submodel_elements.len() > 15,
        "expected a rich battery submodel, got {} elements",
        battery.submodel_elements.len()
    );

    // The whole shell + submodels serialise as valid JSON.
    let shell_json = serde_json::to_value(&shell).unwrap();
    assert_eq!(shell_json["idShort"], "DigitalProductPassport");
    let submodels_json = serde_json::to_value(&submodels).unwrap();
    assert!(submodels_json.is_array());
}

#[test]
fn gs1_digital_link_parsing_for_battery() {
    let url = format!("https://id.gs1.org/01/{VALID_GTIN}/21/LOT-2027-B-0917");
    let link = DigitalLink::parse(&url).expect("should parse valid GS1 Digital Link");

    assert_eq!(link.gtin().expect("a GTIN-keyed link").as_str(), VALID_GTIN);
    assert_eq!(link.serial(), Some("LOT-2027-B-0917"));

    let rebuilt = link.build();
    assert!(rebuilt.contains(VALID_GTIN));
}

#[test]
fn recycler_credential_unlocks_professional_battery_fields() {
    let passport = make_battery_passport();
    // The battery *payload*, extracted from the passport — so it is filtered in
    // the product-group scope, which is where its schema's classes apply.
    let battery_fields =
        serde_json::to_value(passport.product_group_data.as_ref().unwrap()).unwrap();

    // 🚨 The version the catalog currently serves, not a literal.
    //
    // This read `"2.6.0"`, which was current when the test was written and was
    // superseded by v2.7.0. Every leak assertion below was therefore evaluated
    // against a schema that no longer ships: flipping `sohMethodology` to
    // `public` in v2.7.0 left this test green, because it was asking v2.6.0.
    //
    // The guard has to follow the version it guards. This project has already
    // shipped a state-of-health public leak once.
    let current = dpp_domain::ProductGroupCatalog::new()
        .current_schema_version("battery")
        .expect("battery is in the catalog")
        .to_owned();
    let policy = ProductGroupAccessPolicy::for_schema_version("battery", &current)
        .expect("battery in catalog");

    // ── Public audience ─────────────────────────────────────────────────────
    let public = filter_by_classes_in_scope(
        &battery_fields,
        &policy,
        DisclosureSet::PUBLIC,
        DocumentScope::ProductGroupData,
    );
    // Public sees the basics...
    assert!(public.filtered_data.get("productIdentifier").is_some());
    assert!(public.filtered_data.get("batteryChemistry").is_some());
    // ...including the point 1 fields that are publicly accessible in their own
    // right: 1(d) responsible sourcing, and 1(b) critical raw materials.
    assert!(
        public.filtered_data.get("dueDiligenceUrl").is_some(),
        "Annex XIII point 1(d) is publicly accessible"
    );
    assert!(
        public.filtered_data.get("criticalRawMaterials").is_some(),
        "Annex XIII point 1(b) is publicly accessible"
    );
    // ...but NOT point 2 content.
    assert!(public.filtered_data.get("cathodeMaterial").is_none());
    assert!(public.filtered_data.get("sohMethodology").is_none());
    assert!(
        public
            .redacted_fields
            .contains(&"cathodeMaterial".to_string())
    );

    // ── Legitimate interest (via recycler VC) ──────────────────────────────
    let subject = DppCredentialSubject {
        id: "did:web:cellrecycle.example.com".into(),
        name: "CellRecycle B.V.".into(),
        role: CredentialRole::Recycler,
        country: "NL".into(),
        product_groups: vec!["battery".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let credential = CredentialBuilder::new("did:web:battery-authority.eu".into(), subject)
        .expires_in_days(365)
        .build();

    let result = verify_credential_claims(&credential, Some("battery"), &[], Utc::now());
    assert!(result.is_valid(), "recycler credential should be valid");

    if let VerificationResult::Valid { role, .. } = &result {
        let classes = ProductGroup::Battery.classes_for(role);
        let pro = filter_by_classes_in_scope(
            &battery_fields,
            &policy,
            classes,
            DocumentScope::ProductGroupData,
        );
        assert!(pro.filtered_data.get("dueDiligenceUrl").is_some());
        assert!(pro.filtered_data.get("criticalRawMaterials").is_some());
        assert!(pro.filtered_data.get("cathodeMaterial").is_some());
        assert!(pro.filtered_data.get("sohMethodology").is_some());
    } else {
        panic!("expected Valid result for recycler credential");
    }
}

/// The Annex XIII tiers a battery payload is served at, through the one filter.
///
/// This used to exercise `redact_product_group_data`, a second redaction path
/// that matched keys exactly, never recursed, and retained anything unlisted.
/// It is gone; the assertions are not, because what they pin is the regulation
/// rather than the function — and one of them is a recorded correction.
#[test]
fn battery_annex_xiii_points_hold_through_the_filter() {
    let passport = make_battery_passport();
    let policy = ProductGroupAccessPolicy::for_schema_version("battery", &passport.schema_version)
        .expect("the battery schema version this fixture declares is registered");
    let data = serde_json::to_value(passport.product_group_data.as_ref().unwrap())
        .expect("product group data serialises");

    let at = |classes| {
        filter_by_classes_in_scope(&data, &policy, classes, DocumentScope::ProductGroupData)
            .filtered_data
    };

    // Public viewer: point 2 stripped, point 1 retained. `dueDiligenceUrl`
    // (point 1(d)) and `criticalRawMaterials` (point 1(b), and Annex VI Part A
    // point 10 via point 1(a)) are on the public tier — this test asserted the
    // opposite until the annex was read against it.
    let public = at(DisclosureSet::PUBLIC);
    let public_obj = public.as_object().expect("filtered data is an object");
    assert!(public_obj.contains_key("productIdentifier"));
    assert!(public_obj.contains_key("dueDiligenceUrl"));
    assert!(public_obj.contains_key("criticalRawMaterials"));
    assert!(!public_obj.contains_key("disassemblyInstructionsUrl"));

    // Authority sees Restricted and Conformity fields. It does *not* see
    // `Individual` ones — Annex XIII point 4 is for the battery's purchaser, which
    // is why these are sets and not a ranking.
    let authority =
        at(ProductGroup::Battery.classes_for(&CredentialRole::MarketSurveillanceAuthority));
    let conf_obj = authority.as_object().unwrap();
    assert!(conf_obj.contains_key("disassemblyInstructionsUrl"));
    assert!(conf_obj.contains_key("dueDiligenceUrl"));
}

/// What this schema version adds on the individual battery is served to its purchaser and
/// whoever acts for them, and to no other: not to the public, not to an authority, and not to a
/// repairer or a recycler, whose interest Art. 77(2) puts in the model.
#[test]
fn the_state_and_usage_members_are_served_to_the_purchaser_only() {
    let passport = make_battery_passport();
    let policy = ProductGroupAccessPolicy::for_schema_version("battery", &passport.schema_version)
        .expect("the battery schema version this fixture declares is registered");
    let mut data = serde_json::to_value(passport.product_group_data.as_ref().unwrap())
        .expect("product group data serialises");
    // The fixture is an electric-vehicle battery; the stationary set holds the new state members.
    data["stateOfHealth"] = serde_json::json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 90.0,
        "remainingCapacityAh": 88.5,
        "remainingPowerCapabilityPct": 88.0,
        "remainingPowerCapabilityW": 3100.0,
        "selfDischargeRatePctPerMonth": 1.0,
        "selfDischargeRateSeries": [
            { "recordedAt": "2026-03-01T08:30:00Z", "value": 1.0, "unit": "percentPerMonth" },
            { "recordedAt": "2026-09-01T08:30:00Z", "value": 12.5, "unit": "percentPerYear" }
        ]
    });
    // The schema describes the payload and not the tag that says which product group it is.
    let mut payload = data.clone();
    payload
        .as_object_mut()
        .expect("an object")
        .remove("productGroup");
    let verdict = dpp_domain::schemas::VersionedSchemaRegistry::new().validate_strict(
        "battery",
        &passport.schema_version,
        &payload,
    );
    assert!(
        verdict.is_ok(),
        "the fixture, with the stationary set, is valid under its declared version: {verdict:?}"
    );

    let at = |classes| {
        filter_by_classes_in_scope(&data, &policy, classes, DocumentScope::ProductGroupData)
            .filtered_data
    };
    let interested = at(ProductGroup::Battery.classes_for(&CredentialRole::Purchaser));
    assert_eq!(
        interested["stateOfHealth"]["remainingCapacityAh"],
        serde_json::json!(88.5)
    );
    assert_eq!(
        interested["stateOfHealth"]["selfDischargeRateSeries"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        interested["dynamicPerformance"]["remainingUsableEnergyKwh"],
        serde_json::json!(61.5)
    );
    assert_eq!(
        interested["usageHistory"]["temperatureHistogram"]["bins"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
    assert_eq!(
        interested["expectedLifetime"]["harmfulEvents"]["overchargeEvents"],
        serde_json::json!(2)
    );

    for role in every_role() {
        if matches!(
            role,
            CredentialRole::Purchaser | CredentialRole::PurchaserRepresentative
        ) {
            continue;
        }
        let view = at(ProductGroup::Battery.classes_for(&role));
        for key in [
            "stateOfHealth",
            "dynamicPerformance",
            "usageHistory",
            "expectedLifetime",
        ] {
            assert!(view.get(key).is_none(), "{key} is withheld from {role:?}");
        }
    }
}

/// Everybody shows a credential and gets a view of the whole passport. Whom Art. 77(2) does not
/// name gets exactly what everybody sees, credential or not, and `lintResult` is in no view.
#[test]
fn each_holder_of_a_credential_sees_their_part_of_a_battery_passport() {
    use CredentialRole as Role;
    let mut passport = make_battery_passport();
    let Some(ProductGroupData::Battery(battery)) = &mut passport.product_group_data else {
        panic!("a battery");
    };
    battery.test_report_results = Some("Report 42: pass".into());
    passport.lint_result = passport.product_group_data.as_ref().map(run_lint_pack);
    let public = redact_passport(&passport, DisclosureSet::PUBLIC).into_value();

    for role in every_role() {
        let mut subject = make_subject(
            "did:web:reader.example.com",
            "Reader",
            role.clone(),
            vec!["battery".into()],
        );
        if role.is_for_named_passports() {
            subject.passports = vec![passport.id];
        }
        let credential =
            CredentialBuilder::new("did:web:issuer.example.com".into(), subject).build();
        let VerificationResult::Valid { role: proven, .. } =
            verify_credential_claims(&credential, Some("battery"), &[passport.id], Utc::now())
        else {
            panic!("{role:?}: the credential is valid");
        };
        let classes = passport.product_group.classes_for(&proven);
        let view = redact_passport(&passport, classes).into_value();
        let sees = |field: &str| view["productGroupData"].get(field).is_some();

        let (model, tests, item) = match role {
            Role::AuthorisedRepairer
            | Role::Remanufacturer
            | Role::PreparerForReuse
            | Role::Recycler => (true, false, false),
            Role::Purchaser | Role::PurchaserRepresentative => (false, false, true),
            Role::MarketSurveillanceAuthority | Role::NotifiedBody => (true, true, false),
            _ => {
                assert_eq!(view, public, "{role:?}");
                (false, false, false)
            }
        };
        assert_eq!(sees("cathodeMaterial"), model, "{role:?}: point 2");
        assert_eq!(sees("testReportResults"), tests, "{role:?}: point 3");
        assert_eq!(sees("dynamicPerformance"), item, "{role:?}: point 4");
        assert!(view.get("lintResult").is_none(), "{role:?}");
    }
}

/// Two batteries of one model and one category, and somebody who bought the first. They read the
/// data on the first and nothing but the public data of the second. When the first is corrected
/// they read its new passport too.
#[test]
fn whoever_bought_one_battery_reads_nothing_more_of_the_next_one() {
    let bought = make_battery_passport();
    let next = Passport {
        id: dpp_domain::PassportId::new(),
        ..bought.clone()
    };
    let corrected = Passport {
        id: dpp_domain::PassportId::new(),
        supersedes_id: Some(bought.id),
        ..bought.clone()
    };
    let mut subject = make_subject(
        "did:web:rider.example.com",
        "Rider",
        CredentialRole::Purchaser,
        vec!["battery".into()],
    );
    subject.passports = vec![bought.id];
    let credential = CredentialBuilder::new("did:web:shop.example.com".into(), subject).build();

    let view_of = |passport: &Passport| {
        let ids: Vec<_> = [Some(passport.id), passport.supersedes_id]
            .into_iter()
            .flatten()
            .collect();
        let classes = match verify_credential_claims(&credential, Some("battery"), &ids, Utc::now())
        {
            VerificationResult::Valid { role, .. } => passport.product_group.classes_for(&role),
            _ => DisclosureSet::PUBLIC,
        };
        redact_passport(passport, classes).into_value()
    };
    let individual =
        |view: &serde_json::Value| view["productGroupData"].get("dynamicPerformance").is_some();
    assert!(individual(&view_of(&bought)));
    assert!(individual(&view_of(&corrected)));
    assert_eq!(
        view_of(&next),
        redact_passport(&next, DisclosureSet::PUBLIC).into_value()
    );
}

/// Every member of the two histograms, reached through the shared bin definition, carries its
/// own class in the policy built from the schema, and it is the individual tier's.
#[test]
fn every_histogram_member_is_classified_individual_by_path() {
    use dpp_domain::Disclosure;
    let passport = make_battery_passport();
    let policy = ProductGroupAccessPolicy::for_schema_version("battery", &passport.schema_version)
        .expect("the battery schema version this fixture declares is registered");
    for key in ["temperatureHistogram", "stateOfChargeHistogram"] {
        for member in [
            "rangeUnit",
            "valueUnit",
            "bins",
            "bins.lowerBound",
            "bins.upperBound",
            "bins.value",
        ] {
            let path = format!("usageHistory.{key}.{member}");
            assert_eq!(
                policy.field_disclosure.get(&path),
                Some(&Disclosure::Individual),
                "{path}"
            );
        }
    }
}

#[test]
fn expired_battery_credential_denied() {
    let subject = DppCredentialSubject {
        id: "did:web:expired-recycler.example.com".into(),
        name: "Expired Recycler".into(),
        role: CredentialRole::Recycler,
        country: "DE".into(),
        product_groups: vec!["battery".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let mut credential =
        CredentialBuilder::new("did:web:battery-authority.eu".into(), subject).build();
    credential.valid_until = Utc::now() - chrono::Duration::hours(1);

    let result = verify_credential_claims(&credential, Some("battery"), &[], Utc::now());
    assert!(
        matches!(result, VerificationResult::Expired { .. }),
        "expired battery credential must be rejected"
    );
}

#[test]
fn textile_credential_out_of_scope_for_battery() {
    let subject = DppCredentialSubject {
        id: "did:web:textile-repair.example.com".into(),
        name: "Textile Repair Co".into(),
        role: CredentialRole::AuthorisedRepairer,
        country: "FR".into(),
        product_groups: vec!["textile".into()],
        product_categories: vec![],
        passports: vec![],
    };
    let credential =
        CredentialBuilder::new("did:web:authority.example.com".into(), subject).build();

    let result = verify_credential_claims(&credential, Some("battery"), &[], Utc::now());
    assert!(
        matches!(result, VerificationResult::OutOfScope { .. }),
        "textile-scoped credential must not grant battery access"
    );
}
