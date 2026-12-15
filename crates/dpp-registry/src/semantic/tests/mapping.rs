//! Each value mapping, checked on the value it produces.

use dpp_domain::{Granularity, InstrumentCatalog, PassportStatus};
use serde_json::{Map, Value, json};

use super::common::{passport, passport_with, specifications, with_field};
use crate::semantic::{AccessLevel, BatteryProjection, Subgroup, project_battery};

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";
const BATTERY: &str = "https://repository.product-passport.ec.europa.eu/product/batteries/vocabs/";

fn project(passport: &dpp_domain::Passport) -> BatteryProjection {
    project_battery(passport).expect("the battery projects")
}

fn document(projection: &BatteryProjection, level: AccessLevel) -> &Map<String, Value> {
    projection.documents[&level]
        .as_object()
        .expect("a document is a JSON object")
}

fn element<'a>(projection: &'a BatteryProjection, level: AccessLevel, key: &str) -> &'a Value {
    document(projection, level)
        .get(key)
        .unwrap_or_else(|| panic!("`{key}` is missing from the {} document", level.key()))
}

fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

fn number(value: &Value) -> f64 {
    value.as_f64().expect("a JSON number")
}

#[test]
fn chemistry_codes_map_to_the_model_concepts() {
    let cases = [
        ("LFP", "lithiumIonLFP"),
        ("NMC", "lithiumIonNMC"),
        ("NCA", "lithiumIonNCA"),
        ("LCO", "lithiumIonLCO"),
        ("NiMH", "nickelMetalHydride"),
        ("NiCd", "nickelCadmium"),
        ("lead-acid", "leadAcid"),
    ];
    for (code, concept) in cases {
        let data = with_field("industrial", "batteryChemistry", json!(code));
        let projection = project(&passport_with(data));
        let expected = json!([format!("{BATTERY}battery-chemistry#{concept}")]);
        assert_eq!(
            element(&projection, AccessLevel::Pub, "batteryChemistry"),
            &expected,
            "chemistry {code}"
        );
    }
}

#[test]
fn battery_categories_select_their_subgroup_and_concept() {
    let cases = [
        ("ev", Subgroup::Evb, "electricVehicleBattery"),
        ("industrial", Subgroup::Ind, "industrialBattery"),
        ("lmt", Subgroup::Lmt, "lightMeansOfTransportBattery"),
    ];
    for (category, subgroup, concept) in cases {
        let projection = project(&passport(category));
        assert_eq!(projection.subgroup, subgroup);
        assert_eq!(
            element(&projection, AccessLevel::Pub, "batteryCategory"),
            &json!(format!("{BATTERY}battery-category#{concept}"))
        );
    }
}

#[test]
fn only_a_published_passport_is_valid() {
    let valid = format!("{CORE}instance-status#validStatus");
    let invalid = format!("{CORE}instance-status#invalidStatus");
    let mut passport = passport("ev");
    passport.status = PassportStatus::Published;
    assert_eq!(
        element(&project(&passport), AccessLevel::Pub, "dppStatus"),
        &json!(valid)
    );
    for status in [
        PassportStatus::Draft,
        PassportStatus::Suspended,
        PassportStatus::Retired,
        PassportStatus::Superseded,
        PassportStatus::Deactivated,
    ] {
        passport.status = status.clone();
        assert_eq!(
            element(&project(&passport), AccessLevel::Pub, "dppStatus"),
            &json!(invalid),
            "status {status:?}"
        );
    }
}

/// The act fixes batteries at item level (Regulation (EU) 2023/1542 Art. 77), so a
/// passport that states item, or states nothing, is projected as item.
#[test]
fn granularity_is_the_acts_item_level_when_the_passport_agrees_or_states_none() {
    assert_eq!(
        InstrumentCatalog::new().granularity_for("battery"),
        Some(Granularity::Item),
        "the act fixes the level for batteries"
    );
    let item = json!(format!("{CORE}granularity-level#item"));

    let mut passport = passport("ev");
    passport.granularity = Some(Granularity::Item);
    assert_eq!(
        element(&project(&passport), AccessLevel::Pub, "granularity"),
        &item
    );

    passport.granularity = None;
    assert_eq!(
        element(&project(&passport), AccessLevel::Pub, "granularity"),
        &item
    );
}

#[test]
fn core_s_re_used_is_the_models_reused() {
    let data = with_field("ev", "batteryStatus", json!("re-used"));
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Res3, "batteryStatus"),
        &json!(format!("{BATTERY}battery-status#reused"))
    );
}

#[test]
fn units_follow_the_model_and_milliohms_become_ohms() {
    let projection = project(&passport("industrial"));
    let weight = element(&projection, AccessLevel::Pub, "batteryWeight");
    assert_eq!(
        weight["unit"],
        json!(format!("{CORE}measurement-unit#kilogram"))
    );
    assert_close(number(&weight["value"]), 12.5);

    let capacity = element(&projection, AccessLevel::Pub, "batteryCapacity");
    assert_eq!(
        capacity["unit"],
        json!(format!("{CORE}measurement-unit#ampereHour"))
    );
    assert_close(number(&capacity["value"]), 100.0);

    // 0.9 mΩ is 0.0009 Ω, and 1.1 mΩ is 0.0011 Ω.
    let cell = element(&projection, AccessLevel::Pub, "internalCellResistance");
    assert_eq!(cell["unit"], json!(format!("{CORE}measurement-unit#ohm")));
    assert_close(number(&cell["value"]), 0.0009);
    let measured = element(&projection, AccessLevel::Res3, "internalResistance");
    assert_close(number(&measured["value"]), 0.0011);

    let renewable = element(&projection, AccessLevel::Pub, "renewableContentShare");
    assert_eq!(
        renewable["unit"],
        json!(format!("{CORE}measurement-unit#percent"))
    );
    assert_close(number(&renewable["value"]), 12.5);
}

#[test]
fn voltages_carry_the_temperature_range_they_are_stated_at() {
    let projection = project(&passport("ev"));
    let minimal = element(&projection, AccessLevel::Pub, "minimalVoltage");
    assert_close(number(&minimal["value"]), 2.5);
    let range = &minimal["valueRange"];
    assert_eq!(
        range["observedCharacteristic"],
        json!(format!("{CORE}observed-characteristic#temperature"))
    );
    assert_close(number(&range["lowerBound"]), 0.0);
    assert_close(number(&range["upperBound"]), 45.0);
    assert_eq!(
        range["unit"],
        json!(format!("{CORE}measurement-unit#degreeCelsius"))
    );
}

#[test]
fn power_limits_list_both_values_and_state_a_repeat_once() {
    let projection = project(&passport("lmt"));
    let limits = element(&projection, AccessLevel::Pub, "powerLimit")
        .as_array()
        .expect("a list");
    assert_eq!(limits.len(), 2, "the lower and the upper limit");

    let mut data = with_field("lmt", "powerLimitMinW", json!(350.0));
    data.power_limit_max_w = Some(350.0);
    let projection = project(&passport_with(data));
    let limits = element(&projection, AccessLevel::Pub, "powerLimit")
        .as_array()
        .expect("a list");
    assert_eq!(
        limits.len(),
        1,
        "a list the model keeps unique states a repeat once"
    );
}

#[test]
fn manufacturing_date_is_the_year_and_month_and_last_update_is_whole_seconds() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingDate"),
        &json!("2026-03")
    );
    assert_eq!(
        element(&projection, AccessLevel::Pub, "lastUpdate"),
        &json!("2026-06-02T09:30:00Z")
    );
}

#[test]
fn manufacturing_place_splits_into_an_alpha_3_country_and_a_city() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace"),
        &json!({ "manufacturingCountry": "ESP", "manufacturingCity": "Zaragoza" })
    );

    let data = with_field("ev", "manufacturingPlace", json!("de:Berlin"));
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturingPlace")["manufacturingCountry"],
        json!("DEU"),
        "a lower-case alpha-2 code is read as the code it spells"
    );
}

#[test]
fn critical_raw_materials_are_concepts_and_stated_once() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "criticalRawMaterials"),
        &json!([
            format!("{CORE}critical-raw-material#lithium"),
            format!("{CORE}critical-raw-material#graphite"),
        ])
    );

    let data = with_field(
        "ev",
        "criticalRawMaterials",
        json!([{ "name": "lithium" }, { "name": "Lithium" }]),
    );
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "criticalRawMaterials")
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

/// The 34 concepts of the Commission's critical-raw-material vocabulary, each with
/// the notation the model states and its English preferred label. The archive the
/// vocabulary comes from is not committed, so the list is restated here.
const CRITICAL_RAW_MATERIAL_CONCEPTS: [(&str, &str); 34] = [
    ("antimony", "Antimony"),
    ("arsenic", "Arsenic"),
    ("bauxiteAluminaAluminium", "Bauxite/alumina/aluminium"),
    ("baryte", "Baryte"),
    ("beryllium", "Beryllium"),
    ("bismuth", "Bismuth"),
    ("boron", "Boron"),
    ("cobalt", "Cobalt"),
    ("cokingCoal", "Coking coal"),
    ("copper", "Copper"),
    ("feldspar", "Feldspar"),
    ("fluorspar", "Fluorspar"),
    ("gallium", "Gallium"),
    ("germanium", "Germanium"),
    ("hafnium", "Hafnium"),
    ("helium", "Helium"),
    ("heavyRareEarthElements", "Heavy rare earth elements"),
    ("lightRareEarthElements", "Light rare earth elements"),
    ("lithium", "Lithium"),
    ("magnesium", "Magnesium"),
    ("manganese", "Manganese"),
    ("graphite", "Graphite"),
    ("nickelBatteryGrade", "Nickel – battery grade"),
    ("niobium", "Niobium"),
    ("phosphateRock", "Phosphate rock"),
    ("phosphorus", "Phosphorus"),
    ("platinumGroupMetals", "Platinum group metals"),
    ("scandium", "Scandium"),
    ("siliconMetal", "Silicon metal"),
    ("strontium", "Strontium"),
    ("tantalum", "Tantalum"),
    ("titaniumMetal", "Titanium metal"),
    ("tungsten", "Tungsten"),
    ("vanadium", "Vanadium"),
];

#[test]
fn every_critical_raw_material_concept_can_be_produced() {
    for (notation, label) in CRITICAL_RAW_MATERIAL_CONCEPTS {
        let iri = crate::semantic::vocabulary::critical_raw_material(label)
            .unwrap_or_else(|e| panic!("`{label}` has no mapping to `{notation}`: {e}"));
        assert_eq!(iri, format!("{CORE}critical-raw-material#{notation}"));
    }
}

#[test]
fn a_critical_raw_material_is_projected_whatever_its_concept() {
    let names: Vec<Value> = CRITICAL_RAW_MATERIAL_CONCEPTS
        .iter()
        .map(|(_, label)| json!({ "name": label }))
        .collect();
    let data = with_field("ev", "criticalRawMaterials", Value::Array(names));
    let projection = project(&passport_with(data));
    let emitted = element(&projection, AccessLevel::Pub, "criticalRawMaterials")
        .as_array()
        .expect("a list");
    assert_eq!(emitted.len(), CRITICAL_RAW_MATERIAL_CONCEPTS.len());
}

#[test]
fn spelling_variants_of_a_critical_raw_material_map_to_its_concept() {
    for (name, notation) in [
        ("Barite", "baryte"),
        ("Platinum-group metals", "platinumGroupMetals"),
        ("Nickel - battery grade", "nickelBatteryGrade"),
        ("Battery-grade nickel", "nickelBatteryGrade"),
    ] {
        let iri = crate::semantic::vocabulary::critical_raw_material(name)
            .unwrap_or_else(|e| panic!("`{name}`: {e}"));
        assert_eq!(iri, format!("{CORE}critical-raw-material#{notation}"));
    }
}

#[test]
fn hazardous_substance_names_are_stated_once() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "hazardousSubstances"),
        &json!(["Lithium", "Electrolyte solvent"])
    );
}

#[test]
fn the_separate_collection_symbol_is_asserted_only_where_marking_is_recorded() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "separateCollectionSymbol"),
        &json!(true)
    );

    let data = with_field("ev", "markingInformation", Value::Null);
    let projection = project(&passport_with(data));
    assert!(!document(&projection, AccessLevel::Pub).contains_key("separateCollectionSymbol"));
}

#[test]
fn the_chemical_symbol_follows_the_declared_hazard_symbol() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "chemicalSymbol"),
        &json!([format!("{BATTERY}battery-chemical-symbol#cadmiumSymbol")])
    );
    let data = with_field("ev", "hazardSymbol", json!("lead"));
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "chemicalSymbol"),
        &json!([format!("{BATTERY}battery-chemical-symbol#leadSymbol")])
    );
}

#[test]
fn the_expected_lifetime_in_years_is_a_whole_number_or_left_out() {
    let projection = project(&passport("lmt"));
    assert_eq!(
        element(&projection, AccessLevel::Res3, "expectedLifetimeYears"),
        &json!(8)
    );

    let mut value = serde_json::to_value(super::common::battery("lmt")).expect("serialises");
    value["dynamicPerformance"]["expectedLifetimeYears"] = json!(8.5);
    let data = serde_json::from_value(value).expect("reads back");
    let projection = project(&passport_with(data));
    assert!(!document(&projection, AccessLevel::Res3).contains_key("expectedLifetimeYears"));
}

#[test]
fn the_manufacturer_contact_is_a_website_or_a_mailto_uri() {
    let mut passport = passport("ev");
    passport.manufacturer.electronic_address = Some("https://example.com/contact".into());
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturerContactDetails"),
        &json!({ "manufacturerWebsite": "https://example.com/contact" })
    );

    passport.manufacturer.electronic_address = Some("info@example.com".into());
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturerContactDetails"),
        &json!({ "manufacturerEmail": "mailto:info@example.com" })
    );

    passport.manufacturer.electronic_address = Some("the front desk".into());
    let projection = project(&passport);
    assert!(!document(&projection, AccessLevel::Pub).contains_key("manufacturerContactDetails"));
}

#[test]
fn the_manufacturer_block_and_the_registrant_are_read_from_the_passport() {
    let passport = passport("ev");
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturerIdentification"),
        &json!({
            "manufacturerName": "Example Cell Works Ltd.",
            "manufacturerTradeName": "ExampleCell",
            "manufacturerTrademark": "EXAMPLECELL",
        })
    );
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturerPostalAddress"),
        &json!("1 Example Road, 00000 Testville")
    );
    assert_eq!(
        element(&projection, AccessLevel::Pub, "registrantIdentity"),
        &json!("did:web:cells.example.com")
    );
    assert_eq!(
        element(&projection, AccessLevel::Pub, "digitalProductPassportId"),
        &json!(passport.id.to_string())
    );
}

#[test]
fn the_product_identifier_is_the_gtin_or_the_identifier_text() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "uniqueProductIdentifier"),
        &json!("09506000134352")
    );

    let data = with_field(
        "ev",
        "productIdentifier",
        json!({ "scheme": "identificationLink", "url": "https://example.com/id/1" }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "uniqueProductIdentifier"),
        &json!("https://example.com/id/1")
    );
}

#[test]
fn the_state_of_health_set_of_the_subgroup_is_read() {
    let projection = project(&passport("ev"));
    assert_eq!(
        element(&projection, AccessLevel::Res3, "stateOfCertifiedEnergy"),
        &json!({ "unit": format!("{CORE}measurement-unit#percent"), "value": 92.5 })
    );

    let projection = project(&passport("lmt"));
    let ohmic = element(&projection, AccessLevel::Res3, "ohmicResistance");
    assert_close(number(&ohmic["value"]), 0.012);
    assert_eq!(
        projection.subgroup,
        Subgroup::Lmt,
        "the stationary set is the light-means set"
    );
}

#[test]
fn the_recorded_content_specifications_are_emitted_unchanged_at_every_level() {
    for (category, subgroup) in [("ev", "evb"), ("industrial", "ind"), ("lmt", "lmt")] {
        let projection = project(&passport(category));
        let recorded = json!(specifications(subgroup));
        for level in AccessLevel::ALL {
            assert_eq!(
                element(&projection, level, "contentSpecificationIds"),
                &recorded,
                "{category} at {}",
                level.key()
            );
        }
    }
}

/// The value is what the passport records, not what its subgroup would suggest: the
/// list is passed through in the order and with the entries it was recorded with,
/// even when they name a different release or subgroup.
#[test]
fn the_content_specifications_are_recorded_never_derived_from_the_subgroup() {
    let mut passport = passport("ev");
    passport.content_specifications = vec![
        "https://specifications.example/batteries/2.0.0".to_owned(),
        "https://specifications.example/core/2.0.0".to_owned(),
    ];
    let projection = project(&passport);
    for level in AccessLevel::ALL {
        assert_eq!(
            element(&projection, level, "contentSpecificationIds"),
            &json!([
                "https://specifications.example/batteries/2.0.0",
                "https://specifications.example/core/2.0.0"
            ]),
            "at {}",
            level.key()
        );
    }
}

#[test]
fn a_blank_trade_mark_is_left_out_and_the_identifier_is_not_projected() {
    let mut passport = passport("ev");
    passport.manufacturer.registered_trade_mark = Some("   ".into());
    passport.manufacturer.identifier = Some(
        dpp_domain::ActorIdentifier::iso6523(dpp_domain::Icd::lei(), "529900T8BM49AURSDO55")
            .expect("an LEI"),
    );
    let projection = project(&passport);
    assert_eq!(
        element(&projection, AccessLevel::Pub, "manufacturerIdentification"),
        &json!({
            "manufacturerName": "Example Cell Works Ltd.",
            "manufacturerTradeName": "ExampleCell",
        }),
        "a blank mark is not stated, and the model has no element for the identifier"
    );
}
