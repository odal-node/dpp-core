//! The schema and the Rust types agree on what a document reference, a symbol list, a
//! waste item, a histogram and a count may hold.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it,
//! and the two must give one answer. A value the schema accepts and the type refuses makes a
//! document that validates and then fails to read, which is the failure the typed date fields
//! once had.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use crate::document::DocumentReference;
use crate::product_group::{
    BatteryData, ChemicalSymbols, ExpectedLifetime, StateOfHealth, UsageHistory,
    WasteBatteryManagement,
};
use crate::schemas::VersionedSchemaRegistry;

/// The five properties that hold a document reference.
const DOCUMENT_KEYS: [&str; 5] = [
    "euDeclarationOfConformityDocument",
    "dismantlingInformationDocument",
    "sparePartsDocument",
    "safetyMeasuresDocument",
    "testReportDocument",
];

/// A battery that validates against the current schema, with `member` set at `key`.
fn battery_with(key: &str, member: Value) -> Value {
    let mut value =
        serde_json::to_value(crate::test_support::sample_battery_data()).expect("serialises");
    value[key] = member;
    value
}

fn schema_accepts(instance: &Value) -> bool {
    let registry = VersionedSchemaRegistry::new();
    let (version, _) = registry.latest("battery").expect("battery schema exists");
    registry.validate("battery", version, instance).is_ok()
}

#[test]
fn the_baseline_battery_validates_and_reads() {
    let value = battery_with("batteryModelId", json!("LFP-64-A"));
    assert!(schema_accepts(&value));
    assert!(serde_json::from_value::<BatteryData>(value).is_ok());
}

/// The links a locator check was written for: an empty host, a host emptied by user
/// information or a port, the scheme in any letter case, and a plain valid link.
const URLS: [&str; 22] = [
    "https://example.com/doc.pdf",
    "http://example.com",
    "HTTPS://Example.com/Doc.PDF",
    "Http://example.com/x?q#f",
    "https://user@example.com/doc.pdf",
    "https://user:secret@example.com:8443/doc.pdf",
    "https://[::1]/doc.pdf",
    "https://example.com:8443",
    "https:///doc.pdf",
    "https://",
    "https://?q",
    "https://#f",
    "https://user@/doc.pdf",
    "https://@/doc.pdf",
    "https://user@@/doc.pdf",
    "https://:443/doc.pdf",
    "https://user@:443/doc.pdf",
    "ftp://example.com/doc.pdf",
    "example.com/doc.pdf",
    "https://example.com/a b",
    "https://example.com/ü",
    "https://exämple.com/",
];

#[test]
fn the_schema_and_the_type_agree_on_which_links_are_locators() {
    for key in DOCUMENT_KEYS {
        for url in URLS {
            let member = json!({ "url": url, "mediaType": "application/pdf" });
            let by_schema = schema_accepts(&battery_with(key, member));
            let by_type = DocumentReference::new(url, "application/pdf", None).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {url:?}");
        }
    }
    // Both ends of the corpus are as expected, so agreeing on refusing everything would fail.
    let accepted = URLS
        .iter()
        .filter(|url| DocumentReference::new(**url, "application/pdf", None).is_ok())
        .count();
    assert_eq!(accepted, 8);
}

#[test]
fn the_schema_and_the_type_agree_on_which_media_types_are_names() {
    for media_type in [
        "application/pdf",
        "text/html",
        "image/svg+xml",
        "APPLICATION/PDF",
        "pdf",
        "",
        "application/",
        "/pdf",
        "application/pdf; charset=utf-8",
        "application/pdf/x",
        " application/pdf",
        "application/pdf ",
    ] {
        let member = json!({ "url": "https://example.com/d", "mediaType": media_type });
        let by_schema = schema_accepts(&battery_with("testReportDocument", member));
        let by_type = DocumentReference::new("https://example.com/d", media_type, None).is_ok();
        assert_eq!(by_schema, by_type, "{media_type:?}");
    }
}

/// A title is absent, null or says something. Blank is refused by both.
#[test]
fn the_schema_and_the_type_agree_on_blank_titles() {
    for key in DOCUMENT_KEYS {
        for title in [
            json!("Declaration"),
            json!(" Declaration "),
            json!(""),
            json!(" "),
            json!("\t\n"),
            json!("\u{a0}"),
        ] {
            let member =
                json!({ "url": "https://example.com/d", "mediaType": "text/html", "title": title });
            let by_schema = schema_accepts(&battery_with(key, member));
            let text = title.as_str().map(str::to_owned);
            let by_type =
                DocumentReference::new("https://example.com/d", "text/html", text).is_ok();
            assert_eq!(by_schema, by_type, "{key}: {title}");
        }
        // Absent is fine to both; a stored null reads as absent and the schema allows it.
        let absent = json!({ "url": "https://example.com/d", "mediaType": "text/html" });
        assert!(schema_accepts(&battery_with(key, absent)));
        let null =
            json!({ "url": "https://example.com/d", "mediaType": "text/html", "title": null });
        assert!(schema_accepts(&battery_with(key, null.clone())));
        assert!(serde_json::from_value::<DocumentReference>(null).is_ok());
    }
}

#[test]
fn the_schema_and_the_type_agree_that_a_symbol_is_stated_once() {
    for symbols in [
        json!(["cadmium"]),
        json!(["lead", "cadmium"]),
        json!(["cadmium", "cadmium"]),
        json!(["lead", "cadmium", "lead"]),
        json!(["cadmium", "mercury"]),
    ] {
        let by_schema = schema_accepts(&battery_with("chemicalSymbols", symbols.clone()));
        let by_type = serde_json::from_value::<ChemicalSymbols>(symbols.clone()).is_ok();
        assert_eq!(by_schema, by_type, "{symbols}");
    }
}

/// A waste item that is blank states nothing, and the schema refuses it, as the content gate
/// treats it as absent. One that says something validates and reads.
#[test]
fn a_blank_waste_item_is_refused_by_the_schema() {
    for blank in ["", " ", "\t\n"] {
        let block = json!({ "separateCollectionPoints": blank });
        assert!(
            !schema_accepts(&battery_with("wasteBatteryManagement", block)),
            "{blank:?}"
        );
    }
    let block = json!({ "separateCollectionPoints": "Municipal collection points." });
    assert!(schema_accepts(&battery_with(
        "wasteBatteryManagement",
        block.clone()
    )));
    assert!(serde_json::from_value::<WasteBatteryManagement>(block).is_ok());
}

/// A histogram written as the schema words it.
fn histogram(range_unit: &str, value_unit: &str, bins: Value) -> Value {
    json!({ "rangeUnit": range_unit, "valueUnit": value_unit, "bins": bins })
}

/// A bin that holds `value` over a range of 0 to 1.
fn bin(value: Value) -> Value {
    json!({ "lowerBound": 0.0, "upperBound": 1.0, "value": value })
}

/// A battery whose usage history holds `member` at `key`, judged by the schema, and the
/// same usage history judged by the type that reads it.
fn usage_agrees(key: &str, member: &Value) {
    let usage = json!({ key: member });
    let by_schema = schema_accepts(&battery_with("usageHistory", usage.clone()));
    let by_type = serde_json::from_value::<UsageHistory>(usage).is_ok();
    assert_eq!(by_schema, by_type, "{key}: {member}");
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_histogram_holds() {
    let good = histogram("celsius", "hours", json!([bin(json!(2.5))]));
    for member in [
        json!(null),
        good.clone(),
        histogram("percent", "percent", json!([bin(json!(0))])),
        histogram("celsius", "hours", json!([])),
        histogram("celsius", "hours", json!([bin(json!(-0.1))])),
        histogram("celsius", "hours", json!([bin(json!("1"))])),
        histogram("kelvin", "hours", json!([bin(json!(1))])),
        histogram("celsius", "days", json!([bin(json!(1))])),
        histogram("Celsius", "hours", json!([bin(json!(1))])),
        // The bounds are not compared with each other, by either.
        histogram(
            "celsius",
            "hours",
            json!([{ "lowerBound": 5.0, "upperBound": -5.0, "value": 1.0 }]),
        ),
        json!({ "rangeUnit": "celsius", "valueUnit": "hours" }),
        json!({ "rangeUnit": "celsius", "bins": [bin(json!(1))] }),
        json!({ "valueUnit": "hours", "bins": [bin(json!(1))] }),
        json!({ "rangeUnit": "celsius", "valueUnit": "hours", "bins": [{ "lowerBound": 0.0, "upperBound": 1.0 }] }),
        json!({ "rangeUnit": "celsius", "valueUnit": "hours", "bins": [{ "upperBound": 1.0, "value": 1.0 }] }),
        json!([]),
        json!("celsius"),
    ] {
        for key in ["temperatureHistogram", "stateOfChargeHistogram"] {
            usage_agrees(key, &member);
        }
    }
    // A key the type does not know is ignored by it, as in every other object, and refused
    // by the schema: the type is the lenient side.
    let unknown = json!({ "rangeUnit": "celsius", "valueUnit": "hours", "bins": [bin(json!(1))], "extra": 1 });
    let usage = json!({ "temperatureHistogram": unknown });
    assert!(!schema_accepts(&battery_with("usageHistory", usage)));
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_count_holds() {
    let counts = [
        json!(null),
        json!(0),
        json!(7),
        json!(4_294_967_295_u64),
        json!(4_294_967_296_u64),
        json!(-1),
        json!(1.5),
        json!("3"),
    ];
    for key in [
        "chargingCycles",
        "dischargingCycles",
        "chargeDischargeCycles",
    ] {
        for count in &counts {
            // chargeDischargeCycles has no maximum in the schema: it is not new, and the
            // type's width is its own business. It is compared only below the width.
            if key == "chargeDischargeCycles" && count == &json!(4_294_967_296_u64) {
                continue;
            }
            usage_agrees(key, count);
        }
    }

    let lifetime = |events: Value| {
        json!({
            "energyThroughputKwh": 1.0,
            "capacityThroughputAh": 1.0,
            "fullEquivalentCycles": 1.0,
            "harmfulEvents": events
        })
    };
    for count in &counts {
        let member = lifetime(json!({ "overchargeEvents": count }));
        let by_schema = schema_accepts(&battery_with("expectedLifetime", member.clone()));
        let by_type = serde_json::from_value::<ExpectedLifetime>(member).is_ok();
        assert_eq!(by_schema, by_type, "overchargeEvents: {count}");
    }
}

/// A figure that is negative is refused by the schema, which is the safe side: a
/// document that validates is one the type reads. The type reads the number as it is.
#[test]
fn a_negative_time_is_refused_by_the_schema() {
    for key in [
        "hoursAboveTemperatureRange",
        "hoursBelowTemperatureRange",
        "hoursChargingAboveTemperatureRange",
        "hoursChargingBelowTemperatureRange",
    ] {
        for (hours, accepted) in [(json!(0), true), (json!(12.5), true), (json!(-0.5), false)] {
            let member = json!({
                "energyThroughputKwh": 1.0,
                "capacityThroughputAh": 1.0,
                "fullEquivalentCycles": 1.0,
                "harmfulEvents": { key: hours }
            });
            assert_eq!(
                schema_accepts(&battery_with("expectedLifetime", member.clone())),
                accepted,
                "{key}: {hours}"
            );
            if accepted {
                assert!(serde_json::from_value::<ExpectedLifetime>(member).is_ok());
            }
        }
    }
}

/// A stationary or light-means state of health holding `members` beside the two items
/// every such set states.
fn stationary_health(members: &Value) -> Value {
    let mut health = json!({
        "parameterSet": "stationaryOrLmt",
        "remainingCapacityPct": 90.0,
        "selfDischargeRatePctPerMonth": 1.0,
    });
    for (key, member) in members.as_object().expect("members are an object") {
        health[key] = member.clone();
    }
    health
}

#[test]
fn the_schema_and_the_type_agree_on_what_a_self_discharge_series_holds() {
    let reading = |at: Value, value: Value, unit: Value| json!({ "recordedAt": at, "value": value, "unit": unit });
    let when = json!("2026-03-01T08:30:00Z");
    for series in [
        json!(null),
        json!([]),
        json!([reading(when.clone(), json!(0.75), json!("percentPerMonth"))]),
        json!([
            reading(when.clone(), json!(0), json!("percentPerYear")),
            reading(
                json!("2026-09-01T08:30:00+02:00"),
                json!(10.5),
                json!("percentPerYear")
            ),
        ]),
        // The same moment twice, and a later one first: a series is as it was recorded.
        json!([
            reading(when.clone(), json!(1), json!("percentPerMonth")),
            reading(when.clone(), json!(2), json!("percentPerYear")),
        ]),
        json!([reading(when.clone(), json!(1), json!("percentPerWeek"))]),
        json!([reading(when.clone(), json!(1), json!("PercentPerMonth"))]),
        json!([reading(when.clone(), json!(1), json!(null))]),
        json!([reading(when.clone(), json!("1"), json!("percentPerMonth"))]),
        json!([reading(
            json!("2026-03-01"),
            json!(1),
            json!("percentPerMonth")
        )]),
        json!([reading(
            json!("yesterday"),
            json!(1),
            json!("percentPerMonth")
        )]),
        json!([reading(json!(null), json!(1), json!("percentPerMonth"))]),
        json!([{ "value": 1.0, "unit": "percentPerMonth" }]),
        json!([{ "recordedAt": "2026-03-01T08:30:00Z", "unit": "percentPerMonth" }]),
        json!([{ "recordedAt": "2026-03-01T08:30:00Z", "value": 1.0 }]),
        json!({}),
        json!("percentPerMonth"),
    ] {
        let health = stationary_health(&json!({ "selfDischargeRateSeries": series }));
        let by_schema = schema_accepts(&battery_with("stateOfHealth", health.clone()));
        let by_type = serde_json::from_value::<StateOfHealth>(health).is_ok();
        assert_eq!(by_schema, by_type, "{series}");
    }
}

/// The measured values and the rates are never negative. The schema says so and the type,
/// which reads any number as it does for every other figure, does not: a document that
/// validates is one the type reads, which is the direction that matters.
#[test]
fn a_negative_measured_state_value_is_refused_by_the_schema() {
    let when = json!("2026-03-01T08:30:00Z");
    for members in [
        json!({ "remainingCapacityAh": -1.0 }),
        json!({ "remainingPowerCapabilityW": -1.0 }),
        json!({ "selfDischargeRateSeries": [
            { "recordedAt": when, "value": -0.1, "unit": "percentPerMonth" }
        ] }),
    ] {
        let health = stationary_health(&members);
        assert!(!schema_accepts(&battery_with("stateOfHealth", health)));
    }
    for members in [
        json!({ "remainingCapacityAh": 0.0, "remainingPowerCapabilityW": 0 }),
        json!({ "remainingCapacityAh": 88.5, "remainingPowerCapabilityW": 3100.0 }),
        json!({ "remainingCapacityAh": null, "remainingPowerCapabilityW": null }),
    ] {
        let health = stationary_health(&members);
        assert!(schema_accepts(&battery_with(
            "stateOfHealth",
            health.clone()
        )));
        assert!(serde_json::from_value::<StateOfHealth>(health).is_ok());
    }
    let performance = |energy: Value| json!({ "remainingUsableEnergyKwh": energy });
    for (energy, accepted) in [
        (json!(0), true),
        (json!(61.5), true),
        (json!(null), true),
        (json!(-0.5), false),
        (json!("61.5"), false),
    ] {
        let by_schema = schema_accepts(&battery_with(
            "dynamicPerformance",
            performance(energy.clone()),
        ));
        let by_type = serde_json::from_value::<crate::product_group::DynamicPerformance>(
            performance(energy.clone()),
        )
        .is_ok();
        assert_eq!(by_schema, accepted, "{energy}");
        if accepted {
            assert!(by_type, "{energy}");
        }
    }
}

/// The electric-vehicle set states the state of certified energy and nothing else, so the
/// schema refuses the stationary members there.
#[test]
fn the_electric_vehicle_set_takes_none_of_the_stationary_members() {
    let health = json!({
        "parameterSet": "electricVehicle",
        "socePct": 90.0,
        "selfDischargeRateSeries": [],
    });
    assert!(!schema_accepts(&battery_with("stateOfHealth", health)));
}
