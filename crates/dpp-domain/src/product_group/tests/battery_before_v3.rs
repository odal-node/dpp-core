//! A battery passport from before v3.0.0 stays the passport it was.
//!
//! v3.0.0 is the first version of the battery schema that takes keys away and writes a value in
//! another form. A passport that is signed cannot follow it, so everything an earlier version
//! could state still has to be read, written back unchanged and accepted.

use serde_json::{Value, json};

use super::schema_parity::samples::battery_of_v2_12;
use super::schema_parity::{comparison, samples};
use crate::access::redact_passport;
use crate::catalog::ProductGroupCatalog;
use crate::disclosure::DisclosureSet;
use crate::passport::Passport;
use crate::personal_data::PersonalDataStatement;
use crate::product_group::{
    AsWritten, BatteryChemistries, BatteryData, BatteryStatus, HazardSymbol, Histogram,
    HistogramBin, HistogramRangeUnit, HistogramValueUnit, ProductGroup, ProductGroupData,
};
use crate::schemas::VersionedSchemaRegistry;
use crate::schemas::lens::LensRegistry;
use crate::validation::{check_personal_data, personal_data_marks, validate_passport};

/// A passport that declares v2.12.0 and states everything that version has.
fn passport_of_v2_12() -> Passport {
    Passport {
        product_group: ProductGroup::Battery,
        product_group_data: Some(ProductGroupData::Battery(Box::new(battery_of_v2_12()))),
        schema_version: "2.12.0".into(),
        personal_data: personal_data_marks("battery", "2.12.0")
            .expect("v2.12.0 has a schema")
            .into_iter()
            .map(|field| (field, PersonalDataStatement::NothingHeld))
            .collect(),
        ..crate::test_support::sample_passport()
    }
}

fn read(doc: Value) -> Passport {
    Passport::from_stored(doc, &LensRegistry::new(), &ProductGroupCatalog::new())
        .expect("the stored passport reads")
}

/// The same data as `battery`, without the tag the schemas do not know.
fn payload(battery: BatteryData) -> Value {
    comparison::payload_of(&ProductGroupData::Battery(Box::new(battery)))
}

/// The type still has a place for every key of v2.12.0, and states nothing that version lacks.
#[test]
fn the_battery_type_holds_all_of_v2_12() {
    let schemas = VersionedSchemaRegistry::new();
    let version = "2.12.0".parse().expect("a version");
    let schema: Value =
        serde_json::from_str(schemas.get("battery", &version).expect("the schema")).expect("JSON");
    let data = payload(battery_of_v2_12());
    schemas
        .validate("battery", &version, &data)
        .expect("the sample is a v2.12.0 battery");
    let different: Vec<String> = comparison::mismatches(&schema, "battery", &data)
        .into_iter()
        .map(|mismatch| format!("{mismatch:?}"))
        .collect();
    assert_eq!(different, Vec::<String>::new());
}

/// Read and written back, the stored document is the same, so its signature still covers it.
#[test]
fn a_stored_passport_is_written_back_as_it_was() {
    let stored = serde_json::to_value(passport_of_v2_12()).expect("serialises");
    let data = &stored["productGroupData"];
    assert_eq!(data["batteryChemistry"], "NMC");
    assert_eq!(data["batteryStatus"], "re-used");
    assert_eq!(data["hazardSymbol"], "lead");
    assert_eq!(data["chemicalSymbols"], json!(["cadmium", "lead"]));
    let histogram = &data["usageHistory"]["temperatureHistogram"];
    assert_eq!(histogram["rangeUnit"], "celsius");
    assert_eq!(histogram["valueUnit"], "hours");
    let read = read(stored.clone());
    assert_eq!(read.schema_version, "2.12.0");
    read.check_nothing_left_out()
        .expect("every key of the document has a place in the type");
    assert_eq!(serde_json::to_value(&read).expect("serialises"), stored);
}

/// Before v3.0.0 a battery with no such figure was written with an explicit `null`, and the
/// signature covers that too. A new passport writes nothing.
#[test]
fn a_null_that_was_signed_is_written_back_and_a_new_passport_writes_none() {
    let mut stored = serde_json::to_value(passport_of_v2_12()).expect("serialises");
    stored["productGroupData"]["stateOfHealthPct"] = Value::Null;
    assert_eq!(
        serde_json::to_value(read(stored.clone())).expect("serialises"),
        stored
    );
    let new = payload(crate::test_support::sample_battery_data());
    assert!(new.get("stateOfHealthPct").is_none(), "{new}");
}

/// The view a reader gets is built from the typed passport, so it states the earlier forms too.
#[test]
fn the_public_view_states_what_was_signed() {
    let stored = serde_json::to_value(passport_of_v2_12()).expect("serialises");
    let view = redact_passport(&read(stored.clone()), DisclosureSet::PUBLIC).into_value();
    for key in [
        "batteryChemistry",
        "euDeclarationOfConformity",
        "euDeclarationOfConformityDocument",
        "hazardSymbol",
        "markingInformation",
        "wasteBatteryInformation",
    ] {
        assert_eq!(
            view["productGroupData"][key], stored["productGroupData"][key],
            "{key}"
        );
    }
}

/// A draft can still be edited, and the status of a published passport can still change: each is
/// held to the version it declares and not to the newest one.
#[test]
fn a_passport_is_held_to_the_version_it_declares() {
    let passport = passport_of_v2_12();
    validate_passport(&passport).expect("valid against the version it declares");
    passport
        .check_declared_schema()
        .expect("valid against the version it declares");

    let newest = Passport {
        schema_version: comparison::current_version("battery"),
        ..passport
    };
    let refused = validate_passport(&newest)
        .expect_err("v3.0.0 has none of the earlier forms")
        .to_string();
    assert!(refused.contains("/batteryChemistry"), "{refused}");
}

/// What is set on a published passport is stated in the words of the version it declares. The codes
/// are those of v3.0.0, and an earlier version refuses them.
#[test]
fn a_value_set_on_an_earlier_passport_takes_the_word_of_its_version() {
    let histogram = Histogram::new(
        HistogramRangeUnit::Celsius,
        HistogramValueUnit::Hours,
        vec![HistogramBin::new(0.0, 40.0, 1.0)],
    )
    .expect("a histogram");
    let changed = |status, symbol: AsWritten<HazardSymbol>, temperature: Histogram| {
        let mut battery = battery_of_v2_12();
        battery.battery_status = Some(status);
        battery.chemical_symbols = Some(vec![symbol].try_into().expect("one symbol"));
        let usage = battery.usage_history.as_mut().expect("a use history");
        usage.temperature_histogram = Some(temperature.try_into().expect("in Celsius"));
        validate_passport(&Passport {
            product_group_data: Some(ProductGroupData::Battery(Box::new(battery))),
            ..passport_of_v2_12()
        })
    };

    changed(
        AsWritten::earlier(BatteryStatus::ReUsed),
        AsWritten::earlier(HazardSymbol::Lead),
        histogram.clone().in_earlier_words(),
    )
    .expect("v2.12.0 knows these words");
    let refused = changed(
        BatteryStatus::ReUsed.into(),
        HazardSymbol::Lead.into(),
        histogram,
    )
    .expect_err("v2.12.0 has no codes")
    .to_string();
    for field in [
        "/batteryStatus",
        "/chemicalSymbols/0",
        "/rangeUnit",
        "/valueUnit",
    ] {
        assert!(refused.contains(field), "{field}: {refused}");
    }
}

/// The other way round too: a passport cannot state a list under a version that has one text.
#[test]
fn the_forms_of_v3_are_refused_under_an_earlier_version() {
    let passport = Passport {
        product_group_data: Some(samples::battery()),
        ..passport_of_v2_12()
    };
    assert!(validate_passport(&passport).is_err());
}

/// An earlier version marks a field that v3.0.0 no longer has. It still needs its statement.
#[test]
fn a_field_only_an_earlier_version_has_still_needs_its_statement() {
    let mut passport = passport_of_v2_12();
    passport.personal_data.remove("usageHistory.negativeEvents");
    let refused = validate_passport(&passport)
        .expect_err("the statement is missing")
        .to_string();
    assert!(refused.contains("negativeEvents"), "{refused}");
}

/// v2.6.0 and v2.7.0 do not mark the negative events, and v3.0.0 no longer has them. The versions
/// between mark them, so a passport that old needs its statement too, and may make it.
#[test]
fn a_field_marked_between_the_declared_and_the_current_version_needs_its_statement() {
    let marked = "usageHistory.negativeEvents";
    for version in ["2.6.0", "2.7.0"] {
        let marks = personal_data_marks("battery", version).expect("a shipped version");
        assert!(!marks.contains(marked), "{version}");
        let mut passport = Passport {
            schema_version: version.into(),
            ..passport_of_v2_12()
        };
        assert_eq!(check_personal_data(&passport), [], "{version}");

        passport.personal_data.remove(marked);
        let refused = check_personal_data(&passport);
        assert_eq!(refused.len(), 1, "{version}: {refused:?}");
        assert_eq!(
            refused[0].field,
            "/productGroupData/usageHistory/negativeEvents"
        );
    }
}

/// The step to v3.0.0 would make this passport readable by leaving out the document this build
/// cannot read, and every superseded key with it. A stored read keeps the passport whole instead.
#[test]
fn a_read_never_uses_a_lens_that_may_lose_something() {
    let mut stored = serde_json::to_value(passport_of_v2_12()).expect("serialises");
    let data = &mut stored["productGroupData"];
    assert!(data.get("hazardSymbol").is_some(), "a superseded key");
    // `ZZ` is a well-formed region and no country, and the document has no digest.
    data["dismantlingInformationDocument"] = json!([{
        "url": "https://example.com/dismantling.pdf",
        "mediaType": "application/pdf",
        "language": "en-ZZ"
    }]);

    let read = read(stored.clone());
    assert!(
        matches!(
            read.product_group_data,
            Some(ProductGroupData::Unread { .. })
        ),
        "{:?}",
        read.product_group_data
    );
    assert_eq!(serde_json::to_value(&read).expect("serialises"), stored);
}

/// A passport this old is read through the lenses, because its `gtin` has another form now. The
/// read stops there. The step to v3.0.0 would drop the markings, which the type still holds.
#[test]
fn a_read_through_the_lenses_goes_no_further_than_it_has_to() {
    let mut doc = serde_json::to_value(passport_of_v2_12()).expect("serialises");
    doc["schemaVersion"] = "2.6.0".into();
    doc["productGroupData"] = json!({
        "productGroup": "battery",
        "gtin": "09506000134352",
        "batteryChemistry": "LFP",
        "batteryType": "ev",
        "nominalVoltageV": 3.2,
        "nominalCapacityAh": 100.0,
        "co2ePerUnitKg": 85.4,
        "markingInformation": "Separate collection symbol applied"
    });
    let Some(ProductGroupData::Battery(battery)) = read(doc).product_group_data else {
        panic!("the battery reads as typed data");
    };
    assert_eq!(
        battery.marking_information.as_deref(),
        Some("Separate collection symbol applied")
    );
    assert_eq!(
        battery.battery_chemistry,
        BatteryChemistries::from_earlier_text("LFP")
    );
}

/// Shown as v3.0.0, the data takes the new forms. What that version has no place for is left out
/// of the view and never moved into another key, and the passport itself keeps it.
#[test]
fn shown_as_v3_the_data_is_a_v3_battery() {
    let mut data = payload(battery_of_v2_12());
    data["batteryChemistry"] = "lead-acid".into();
    data["criticalRawMaterials"] = json!([{ "name": "Coking coal" }, { "name": "nickel" }]);
    data["safetyMeasuresDocument"][0]
        .as_object_mut()
        .expect("a reference")
        .remove("integrity");

    let derived = LensRegistry::new()
        .upcast_str("battery", &data, "2.12.0", "3.0.0")
        .expect("a lens bridges the two");
    assert!(derived.lossy);
    let shown = &derived.data;
    VersionedSchemaRegistry::new()
        .validate_strict("battery", "3.0.0", shown)
        .expect("the view is a v3.0.0 battery");

    assert_eq!(shown["batteryChemistry"], json!(["leadAcid"]));
    assert_eq!(shown["batteryStatus"], "reused");
    assert_eq!(
        shown["chemicalSymbols"],
        json!(["cadmiumSymbol", "leadSymbol"])
    );
    let histogram = &shown["usageHistory"]["temperatureHistogram"];
    assert_eq!(histogram["rangeUnit"], "degreeCelsius");
    assert_eq!(histogram["valueUnit"], "hour");
    // Plain nickel is not the battery-grade nickel of the list, so it stays the text it is.
    assert_eq!(
        shown["criticalRawMaterials"],
        json!([{ "name": "cokingCoal" }, { "name": "nickel" }])
    );
    assert_eq!(
        shown["euDeclarationsOfConformity"],
        json!([data["euDeclarationOfConformityDocument"]])
    );
    assert_eq!(
        shown["sparePartsDocument"], data["sparePartsDocument"],
        "a reference with a digest stays"
    );
    assert!(
        shown.get("safetyMeasuresDocument").is_none(),
        "v3.0.0 has no reference without a digest"
    );
}

/// `LiFePO4` was never read as LFP, so the view does not start to say it was.
#[test]
fn a_chemistry_the_earlier_versions_had_no_word_for_stays_as_it_is() {
    let lenses = LensRegistry::new();
    let mut data = payload(battery_of_v2_12());
    for text in ["LiFePO4", "lfp", "solid-state"] {
        data["batteryChemistry"] = text.into();
        let derived = lenses
            .upcast_str("battery", &data, "2.12.0", "3.0.0")
            .expect("a lens bridges the two");
        assert_eq!(derived.data["batteryChemistry"], json!([text]));
    }
    data["batteryChemistry"] = " ".into();
    assert!(
        lenses
            .upcast_str("battery", &data, "2.12.0", "3.0.0")
            .is_err()
    );
}
