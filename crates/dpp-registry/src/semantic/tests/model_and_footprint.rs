//! The model-level values, the per-voltage ranges and the symbol statement as the projection
//! reads them, and the carbon footprint, which the model has no element for.

use dpp_domain::Passport;
use serde_json::{Map, Value, json};

use super::common::{passport, passport_with, with_field, with_fields};
use super::omission::{is_emitted, omitted, project};
use crate::semantic::{AccessLevel, BatteryProjection};

const CORE: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";

fn public(projection: &BatteryProjection) -> &Map<String, Value> {
    projection.documents[&AccessLevel::Pub]
        .as_object()
        .expect("a document is a JSON object")
}

fn is_listed(projection: &BatteryProjection, element: &str) -> bool {
    projection
        .omitted
        .iter()
        .any(|o| o.level == AccessLevel::Pub && o.element == element)
}

// ── The discharge C-rate ─────────────────────────────────────────────────

#[test]
fn the_discharge_c_rate_is_a_rate_in_the_unit_of_the_charge_rate() {
    let projection = project(&passport("ev"));
    let discharge = &public(&projection)["cycleLifeDischargeCRate"];
    assert_eq!(discharge["value"], json!(0.5));
    assert_eq!(
        discharge["unit"],
        json!(format!("{CORE}measurement-unit#reciprocalHour"))
    );
    // The charge rate keeps its own element and its own value.
    assert_eq!(
        public(&projection)["cycleLifeChargeCRate"]["value"],
        json!(1.0)
    );
    assert_eq!(
        public(&projection)["cycleLifeChargeCRate"]["unit"],
        discharge["unit"]
    );
}

#[test]
fn the_discharge_c_rate_is_left_out_where_none_is_recorded() {
    let data = with_field("ev", "cycleLifeDischargeCRate", Value::Null);
    let projection = project(&passport_with(data));
    let reason = omitted(&projection, AccessLevel::Pub, "cycleLifeDischargeCRate").reason;
    assert!(reason.contains("not recorded"), "{reason}");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "cycleLifeDischargeCRate"
    ));
}

// ── The identification elements ──────────────────────────────────────────

#[test]
fn a_product_number_and_another_element_are_stated_beside_the_other_members() {
    let data = with_fields(
        "ev",
        json!({
            "batteryProductNumber": "  PN-4680  ",
            "batteryOtherIdentificationElement": "Cell format B"
        }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(
        public(&projection)["batteryIdentification"],
        json!({
            "modelIdentifier": "IC-75-LFP",
            "batchNumber": "BATCH-2026-03-A",
            "serialNumber": "SN-0001",
            "productNumber": "PN-4680",
            "otherIdentificationElement": "Cell format B"
        })
    );
    for element in ["productNumber", "otherIdentificationElement"] {
        assert!(!is_listed(
            &projection,
            &format!("batteryIdentification.{element}")
        ));
    }
}

/// The model takes any one of a model with a batch, a serial number, a product number or
/// another element, so a battery known by its product number alone is identified.
#[test]
fn a_product_number_alone_identifies_the_battery() {
    let data = with_fields(
        "ev",
        json!({ "batteryModelId": null, "batteryProductNumber": "PN-4680" }),
    );
    let mut passport = passport_with(data);
    passport.batch_id = None;
    passport.serial_number = None;
    let projection = project(&passport);
    assert_eq!(
        public(&projection)["batteryIdentification"],
        json!({ "productNumber": "PN-4680" })
    );
    for element in [
        "modelIdentifier",
        "batchNumber",
        "serialNumber",
        "otherIdentificationElement",
    ] {
        omitted(
            &projection,
            AccessLevel::Pub,
            &format!("batteryIdentification.{element}"),
        );
    }
}

#[test]
fn a_blank_product_number_is_not_stated_and_the_identification_with_nothing_left_is_left_out() {
    let data = with_fields(
        "ev",
        json!({
            "batteryModelId": null,
            "batteryProductNumber": "   ",
            "batteryOtherIdentificationElement": ""
        }),
    );
    let mut passport = passport_with(data);
    passport.batch_id = None;
    passport.serial_number = None;
    let projection = project(&passport);
    let reason = omitted(&projection, AccessLevel::Pub, "batteryIdentification").reason;
    assert!(reason.contains("product number"), "{reason}");
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "batteryIdentification"
    ));
}

// ── The temperature range of each voltage ────────────────────────────────

fn bounds(projection: &BatteryProjection, element: &str) -> (f64, f64) {
    let range = &public(projection)[element]["valueRange"];
    (
        range["lowerBound"].as_f64().expect("a lower bound"),
        range["upperBound"].as_f64().expect("an upper bound"),
    )
}

/// A voltage is stated at its own range where it has one. The three own ranges here differ
/// from each other and from the shared one, so each reading is told apart.
#[test]
fn a_voltage_is_stated_at_its_own_range() {
    let data = with_fields(
        "ev",
        json!({
            "minimalVoltageTemperatureRange": { "minC": -10.0, "maxC": 40.0 },
            "nominalVoltageTemperatureRange": { "minC": 5.0, "maxC": 35.0 },
            "maximumVoltageTemperatureRange": { "minC": 10.0, "maxC": 30.0 }
        }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(bounds(&projection, "minimalVoltage"), (-10.0, 40.0));
    assert_eq!(bounds(&projection, "nominalVoltage"), (5.0, 35.0));
    assert_eq!(bounds(&projection, "maximumVoltage"), (10.0, 30.0));
}

/// A voltage with no range of its own is stated at the shared one. The projection has no
/// channel that says so (a document carries nothing the model does not name, and the omitted
/// list holds what is left out), so the fallback is pinned here: nothing is listed for a
/// voltage that took the shared range, and its element is the same as it was before a voltage
/// could state its own.
#[test]
fn a_voltage_with_no_range_of_its_own_takes_the_shared_one_and_nothing_records_it() {
    let before = project(&passport("ev"));
    let data = with_field(
        "ev",
        "nominalVoltageTemperatureRange",
        json!({ "minC": 5.0, "maxC": 35.0 }),
    );
    let after = project(&passport_with(data));
    assert_eq!(bounds(&after, "nominalVoltage"), (5.0, 35.0));
    // The other two have none of their own and are read at the shared range, as before.
    for element in ["minimalVoltage", "maximumVoltage"] {
        assert_eq!(bounds(&after, element), (0.0, 45.0), "{element}");
        assert_eq!(
            public(&after)[element],
            public(&before)[element],
            "{element}"
        );
        assert!(!is_listed(&after, element), "{element}");
    }
    assert_eq!(after.omitted, before.omitted);
}

#[test]
fn a_voltage_with_a_range_of_its_own_and_no_shared_range_is_stated_and_the_others_are_not() {
    let data = with_fields(
        "ev",
        json!({
            "voltageTemperatureRange": null,
            "minimalVoltageTemperatureRange": { "minC": -10.0, "maxC": 40.0 }
        }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(bounds(&projection, "minimalVoltage"), (-10.0, 40.0));
    for element in ["nominalVoltage", "maximumVoltage"] {
        let reason = omitted(&projection, AccessLevel::Pub, element).reason;
        assert!(reason.contains("temperature range"), "{element}: {reason}");
        assert!(!is_emitted(&projection, AccessLevel::Pub, element));
    }
}

/// A range the passport states for a voltage is that voltage's, whether or not the model can
/// hold it. One whose bound is not a finite number leaves the voltage out, and is not
/// replaced by the shared range, which would state a temperature the passport did not give.
#[test]
fn an_own_range_that_cannot_be_stated_leaves_the_voltage_out_and_is_not_replaced() {
    let mut data = with_field(
        "ev",
        "maximumVoltageTemperatureRange",
        json!({ "minC": 0.0, "maxC": 30.0 }),
    );
    data.maximum_voltage_temperature_range
        .as_mut()
        .expect("a range")
        .max_c = f64::INFINITY;
    let projection = project(&passport_with(data));
    let reason = omitted(&projection, AccessLevel::Pub, "maximumVoltage").reason;
    assert!(reason.contains("not a finite number"), "{reason}");
    assert!(!is_emitted(&projection, AccessLevel::Pub, "maximumVoltage"));
    // The others are untouched.
    assert_eq!(bounds(&projection, "minimalVoltage"), (0.0, 45.0));
}

// ── The separate-collection symbol ───────────────────────────────────────

fn symbol(statement: Value, marking: Value) -> BatteryProjection {
    let data = with_fields(
        "ev",
        json!({
            "separateCollectionSymbolApplied": statement,
            "markingInformation": marking
        }),
    );
    project(&passport_with(data))
}

#[test]
fn the_symbol_is_asserted_where_it_is_stated_applied_and_from_nothing_else() {
    // Stated, whatever the marking text says or does not.
    for marking in [json!(null), json!("Crossed-out wheeled bin symbol")] {
        let projection = symbol(json!(true), marking);
        assert_eq!(public(&projection)["separateCollectionSymbol"], json!(true));
        assert!(!is_listed(&projection, "separateCollectionSymbol"));
    }
    // Not stated, with a marking that says something: the text is not read.
    let projection = symbol(json!(null), json!("Crossed-out wheeled bin symbol"));
    assert!(!is_emitted(
        &projection,
        AccessLevel::Pub,
        "separateCollectionSymbol"
    ));
}

/// The two ways of not asserting the symbol are different facts, and each says which it is.
#[test]
fn a_symbol_not_stated_and_one_stated_not_applied_are_left_out_for_different_reasons() {
    let not_stated = symbol(json!(null), json!("Crossed-out wheeled bin symbol"));
    let not_applied = symbol(json!(false), json!("Crossed-out wheeled bin symbol"));
    let first = omitted(&not_stated, AccessLevel::Pub, "separateCollectionSymbol").reason;
    let second = omitted(&not_applied, AccessLevel::Pub, "separateCollectionSymbol").reason;
    assert!(first.contains("not stated"), "{first}");
    assert!(second.contains("not applied"), "{second}");
    assert_ne!(first, second);
    assert!(!is_emitted(
        &not_applied,
        AccessLevel::Pub,
        "separateCollectionSymbol"
    ));
}

// ── The carbon footprint ─────────────────────────────────────────────────

/// The model names no carbon footprint element, so a declaration, the legacy class and the
/// per-unit figure give the documents no key and the omitted list no entry. A key naming one
/// would be a key the model does not name, which the coverage test refuses as well.
#[test]
fn a_carbon_footprint_declaration_has_no_element_in_any_document() {
    let data = with_fields(
        "ev",
        json!({
            "carbonFootprintDeclaration": {
                "carbonFootprintKgCo2ePerKwh": 52.4,
                "lifeCycleStagesKgCo2ePerKwh": { "distribution": 2.3 },
                "euDeclarationOfConformityNumber": "EU-DOC-2026-0042",
                "performanceClass": "B"
            },
            "carbonFootprintClass": "B",
            "co2ePerUnitKg": 85.4
        }),
    );
    let with: Passport = passport_with(data);
    let mut without = passport("ev");
    without.id = with.id;
    let (with, without) = (project(&with), project(&without));
    assert_eq!(with.documents, without.documents);
    assert_eq!(with.omitted, without.omitted);
    for document in with.documents.values() {
        let text = document.to_string().to_lowercase();
        assert!(!text.contains("carbon"), "{text}");
        assert!(!text.contains("footprint"), "{text}");
    }
}
