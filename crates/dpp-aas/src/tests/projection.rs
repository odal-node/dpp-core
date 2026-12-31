//! Projection of product-group fields.

use super::super::*;
use super::common::*;
use super::common::{POINTS_2_AND_3, POINTS_2_AND_4};
use crate::identity::AssetIdentity;
use dpp_domain::DisclosureSet;
use dpp_domain::{
    CarbonFootprintClass, ChemicalSymbols, HazardSymbol, Passport, ProductGroup, ProductGroupData,
};
use serde_json::json;

/// A product group-data key the passport's declared schema version does not know about
/// is dropped, for every audience.
///
/// Disclosure is sourced from the declared version, so an undeclared key is
/// classified by nobody and would fall to the policy default — `Public`. That
/// makes the version-sourced policy *less* safe than the catalog map in exactly
/// one direction, and this is the guard that closes it.
///
/// Reaching this needs an invalid passport: every product group schema sets
/// `additionalProperties: false`, so validation already rejects such a
/// document. Defence in depth, and asserted for the credentialed audience too —
/// an unclassified field is not more disclosable to a repairer than to anyone
/// else.
#[test]
fn a_product_group_field_the_declared_version_does_not_know_is_dropped() {
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(
        battery_data_with_due_diligence(),
    )));

    let mut document = serde_json::to_value(&passport).expect("serialises");
    document["productGroupData"]["smuggledField"] = json!("should not survive");
    let smuggled: Passport = serde_json::from_value(document).expect("round-trips via Other keys");

    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4, POINTS_2_AND_3] {
        let (_, submodels) = build_aas_from_passport(
            &smuggled,
            AssetIdentity::from_passport(&smuggled).expect("the fixture carries an identifier"),
            classes,
        )
        .expect("masking succeeds");
        let serialised = serde_json::to_string(&submodels).expect("serialises");
        assert!(
            !serialised.contains("smuggledField"),
            "{classes:?}: an unclassified product_group field reached the projection"
        );
    }
}

/// A carbon footprint class never projects without the ruleset that produced it.
///
/// `BatteryData::carbon_footprint_class` says of itself that it is "meaningless
/// without the two provenance fields below: the same label denotes different
/// thresholds under different revisions of the scale, and Art. 7(2) requires
/// those thresholds to be reviewed every three years". The mapper emitted the
/// bare label and neither provenance field, so an exported AAS carried a class
/// a consumer had no way to interpret — not a weaker claim than a qualified
/// one, an unfalsifiable one.
///
/// The passport fixtures are all-`None` for these fields, which is why the
/// committed-Environment test never caught it: an unpopulated field cannot
/// reveal a mapping that does not exist.
#[test]
fn a_carbon_footprint_class_projects_with_its_ruleset() {
    let mut data = battery_data_with_due_diligence();
    data.carbon_footprint_class = Some(CarbonFootprintClass::new("B").expect("valid label"));
    data.carbon_footprint_class_ruleset_id = Some("eu-battery-cfb".into());
    data.carbon_footprint_class_ruleset_version = Some("2026.1".into());

    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    let (_, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("masking");
    let json = serde_json::to_string(&submodels).expect("serialises");

    assert!(
        json.contains("carbonFootprintClass"),
        "the class must project"
    );
    assert!(
        json.contains("carbonFootprintClassRulesetId"),
        "and never without the ruleset that produced it"
    );
    assert!(
        json.contains("carbonFootprintClassRulesetVersion"),
        "including the revision, since the scale is reviewed every three years"
    );
}

/// The Annex XIII point 1 conditions and Annex VI Part A safety data reach the
/// projection, not just the passport.
///
/// Each of these is a property of the asset rather than a document about it, so
/// none falls under the document-shaped exclusion the mapper states. They were
/// absent purely because nobody had mapped them, and the committed-Environment
/// fixture could not show it: its battery data leaves every one of them `None`.
#[test]
fn the_point_1_conditions_and_safety_data_project() {
    let mut data = battery_data_with_due_diligence();
    data.usable_extinguishing_agent = Some("Class D dry powder".into());
    data.hazard_symbol = Some(HazardSymbol::Cadmium.into());
    data.chemical_symbols = Some(
        ChemicalSymbols::new(vec![HazardSymbol::Cadmium, HazardSymbol::Lead])
            .expect("two different symbols"),
    );
    data.commercial_warranty_period_months = Some(96);
    data.recycled_content_reporting_year = Some(2026);
    data.expected_lifetime_reference_test = Some("IEC 62660-1:2018".into());
    // Both types are `#[non_exhaustive]`, so they are built through serde
    // rather than a struct literal — which incidentally pins their wire names.
    data.voltage_temperature_range =
        Some(serde_json::from_value(json!({ "minC": -20.0, "maxC": 60.0 })).expect("range"));
    data.hazardous_substances = Some(vec![
        serde_json::from_value(json!({
            "name": "Nickel sulfate",
            "casNumber": "7786-81-4",
            "concentrationPct": 0.4
        }))
        .expect("substance"),
    ]);
    data.battery_model_id = Some("LFP-64-A".into());
    data.manufacturing_place = Some("PL:Wroclaw".into());

    let mut passport = minimal_passport(ProductGroup::Battery);
    // The last version that has the superseded keys beside the ones that replaced them.
    passport.schema_version = "2.12.0".into();
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    let (_, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("masking");
    let json = serde_json::to_string(&submodels).expect("serialises");

    for id in [
        "usableExtinguishingAgent",
        "hazardSymbol",
        "chemicalSymbols",
        "chemicalSymbol_1",
        "commercialWarrantyPeriodMonths",
        "recycledContentReportingYear",
        "expectedLifetimeReferenceTest",
        "voltageTemperatureRange",
        "hazardousSubstances",
        "batteryModelId",
        "manufacturingPlace",
    ] {
        assert!(json.contains(id), "{id} is public and must project");
    }
    // The range is a collection of two numbers, not two loose properties.
    assert!(json.contains("minC") && json.contains("maxC"));
    // Nickel sulfate is Annex VI Part A point 8 content and public.
    assert!(json.contains("7786-81-4"));
}

/// The extinguishing agent and the two reference tests project as a `MultiLanguageProperty` when
/// they are stated by language, beside the plain strings they supersede, which project as they
/// are and are never given a language. The other twelve texts keyed by language are not
/// projected.
#[test]
fn the_texts_keyed_by_language_project_as_multi_language_properties() {
    use dpp_domain::LocalizedText;
    let text = |t: &str| LocalizedText::new([("en-IE", t), ("de-DE", "Deutsch")]).expect("a text");

    let mut data = battery_data_with_due_diligence();
    data.usable_extinguishing_agent = Some("Class D dry powder".into());
    data.extinguishing_agent = Some(text("Dry powder"));
    data.cycle_life_reference_test = Some(text("IEC 62660-1:2018"));
    data.not_in_use_temperature_range_test = Some(text("IEC 62660-1 storage"));
    data.detailed_composition = Some(text("LiFePO4"));
    let mut passport = minimal_passport(ProductGroup::Battery);
    // The last version that has the superseded keys beside the ones that replaced them.
    passport.schema_version = "2.12.0".into();
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    let (_, submodels) =
        build_aas_from_passport(&passport, identity_of(&passport), DisclosureSet::PUBLIC)
            .expect("masking");
    let json = serde_json::to_value(&submodels).expect("serialises");
    let battery = json
        .as_array()
        .and_then(|all| all.iter().find(|s| s["idShort"] == "BatteryTechnicalData"))
        .expect("the battery submodel");
    let elements = battery["submodelElements"].as_array().expect("elements");
    let find = |id: &str| elements.iter().find(|e| e["idShort"] == id);

    let agent = find("extinguishingAgent").expect("the agent projects");
    assert_eq!(agent["modelType"], "MultiLanguageProperty");
    assert_eq!(
        agent["value"],
        serde_json::json!([
            { "language": "de-DE", "text": "Deutsch" },
            { "language": "en-IE", "text": "Dry powder" }
        ])
    );
    for id in ["cycleLifeReferenceTest", "notInUseTemperatureRangeTest"] {
        assert_eq!(find(id).expect(id)["modelType"], "MultiLanguageProperty");
    }
    // The plain string is a plain property, with no language.
    let legacy = find("usableExtinguishingAgent").expect("the legacy string projects");
    assert_eq!(legacy["modelType"], "Property");
    assert_eq!(legacy["value"], "Class D dry powder");
    assert!(legacy.get("language").is_none());
    // A text that is not a property of the asset is not projected.
    assert!(find("detailedComposition").is_none());
}

/// The remaining usable energy and the state of health are measured figures of one
/// battery, and reach a reader who may see them. The use history beside them stays where
/// the mapper states it to be: not projected.
#[test]
fn the_measured_figures_project_and_the_use_history_does_not() {
    let mut data = battery_data_with_due_diligence();
    data.dynamic_performance = Some(Box::new(
        serde_json::from_value(json!({ "remainingUsableEnergyKwh": 61.5 })).expect("performance"),
    ));
    data.usage_history = Some(Box::new(
        serde_json::from_value(json!({
            "chargingCycles": 125,
            "temperatureHistogram": {
                "rangeUnit": "celsius",
                "valueUnit": "hours",
                "bins": [{ "lowerBound": 0.0, "upperBound": 40.0, "value": 10.0 }]
            }
        }))
        .expect("usage"),
    ));
    data.state_of_health = Some(Box::new(
        serde_json::from_value(json!({
            "parameterSet": "stationaryOrLmt",
            "remainingCapacityPct": 90.0,
            "remainingCapacityAh": 88.5,
            "selfDischargeRatePctPerMonth": 1.0,
            "selfDischargeRateSeries": [
                { "recordedAt": "2026-03-01T08:30:00Z", "value": 1.0, "unit": "percentPerMonth" }
            ]
        }))
        .expect("state of health"),
    ));

    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    let projected = |classes| {
        let (_, submodels) =
            build_aas_from_passport(&passport, identity_of(&passport), classes).expect("masking");
        serde_json::to_string(&submodels).expect("serialises")
    };

    let interested = projected(POINTS_2_AND_4);
    let public = projected(DisclosureSet::PUBLIC);
    for id in [
        "remainingUsableEnergyKwh",
        "remainingCapacityAh",
        "selfDischargeRateSeries",
    ] {
        assert!(interested.contains(id), "{id} is not in the projection");
        assert!(!public.contains(id), "{id} is in the public projection");
    }
    for id in ["chargingCycles", "temperatureHistogram"] {
        assert!(!interested.contains(id), "{id} is not projected");
    }
}

/// The model-level values project beside their neighbours, the self-discharge rate as a
/// collection of its figure and its unit. The list of assurances is document-shaped, and stays where the mapper
/// states it to be: not projected, and neither is the carbon footprint declaration.
#[test]
fn the_model_level_values_project_and_the_list_of_assurances_does_not() {
    let mut data = battery_data_with_due_diligence();
    data.cycle_life_discharge_c_rate = Some(0.5);
    data.certified_usable_energy_kwh = Some(0.31);
    data.power_to_energy_ratio_w_per_wh = Some(2.5);
    data.battery_product_number = Some("PN-4680-LFP".into());
    data.battery_other_identification_element = Some("Cell format B".into());
    data.initial_self_discharge_rate = Some(
        serde_json::from_value(json!({ "value": 1.2, "unit": "percentPerMonth" })).expect("rate"),
    );
    data.due_diligence_assurances = Some(
        serde_json::from_value(json!([
            { "url": "https://example.com/assurance.pdf", "mediaType": "application/pdf" }
        ]))
        .expect("assurances"),
    );

    data.carbon_footprint_declaration = Some(
        serde_json::from_value(json!({
            "carbonFootprintKgCo2ePerKwh": 52.4,
            "performanceClass": "B"
        }))
        .expect("declaration"),
    );

    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));
    let projected = |classes| {
        let (_, submodels) =
            build_aas_from_passport(&passport, identity_of(&passport), classes).expect("masking");
        serde_json::to_string(&submodels).expect("serialises")
    };

    let public = projected(DisclosureSet::PUBLIC);
    for id in [
        "cycleLifeDischargeCRate",
        "certifiedUsableEnergyKwh",
        "powerToEnergyRatioWPerWh",
        "batteryProductNumber",
        "batteryOtherIdentificationElement",
    ] {
        assert!(public.contains(id), "{id} is public and must project");
    }
    assert!(public.contains("initialSelfDischargeRate"));
    assert!(public.contains("percentPerMonth"));

    for classes in [DisclosureSet::PUBLIC, POINTS_2_AND_4] {
        let json = projected(classes);
        assert!(!json.contains("dueDiligenceAssurances"));
        assert!(!json.contains("assurance.pdf"));
        assert!(!json.contains("carbonFootprintDeclaration"));
        assert!(!json.contains("carbonFootprintKgCo2ePerKwh"));
    }
}

/// The dismantling information is projected as a reference to each document, like the bare
/// link it supersedes, and stays in the restricted tier: a public reader does not receive it.
#[test]
fn the_dismantling_documents_project_to_a_restricted_audience_only() {
    let reference = |name: &str| {
        dpp_domain::DocumentReference::new(
            format!("https://example.invalid/docs/{name}.pdf"),
            "application/pdf",
            None,
            Some("sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=".to_owned()),
        )
        .expect("a valid document reference")
    };
    let mut data = battery_data_with_due_diligence();
    data.dismantling_information_document = Some(
        dpp_domain::DocumentList::new(vec![reference("dismantling"), reference("exploded-view")])
            .expect("two different references"),
    );
    let mut passport = minimal_passport(ProductGroup::Battery);
    passport.product_group_data = Some(ProductGroupData::Battery(Box::new(data)));

    let rendered = |classes| {
        let (_, submodels) =
            build_aas_from_passport(&passport, identity_of(&passport), classes).expect("masking");
        serde_json::to_string(&submodels).expect("serialises")
    };
    let restricted = rendered(POINTS_2_AND_4);
    // One reference element for each document, with an idShort of its own.
    assert!(restricted.contains("dismantlingInformationDocument_0"));
    assert!(restricted.contains("dismantlingInformationDocument_1"));
    assert!(restricted.contains("https://example.invalid/docs/dismantling.pdf"));
    assert!(restricted.contains("https://example.invalid/docs/exploded-view.pdf"));
    // Only the link projects: the integrity stays on the passport.
    assert!(!restricted.contains("sha256-"));
    let public = rendered(DisclosureSet::PUBLIC);
    assert!(!public.contains("dismantlingInformationDocument"));
    assert!(!public.contains("dismantling.pdf"));
}
