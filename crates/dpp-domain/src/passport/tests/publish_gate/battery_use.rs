//! A new battery publishes without a state of health and a use history, and a used one does not.

use super::battery_content::{MARCH_2027, battery_field, publishable_battery, refusal_paths};
use crate::passport::Passport;
use crate::product_group::{
    BatteryData, BatteryStatus, BatteryType, ExpectedLifetime, HarmfulEvents, UsageHistory,
};
use serde_json::{Value, json};

/// The use history the four points of Annex XIII 4(d) ask for.
pub(super) fn use_history() -> UsageHistory {
    UsageHistory {
        charge_discharge_cycles: Some(120),
        negative_events_description: Some(crate::test_support::sample_text("None recorded")),
        temperature_histogram: Some(crate::test_support::sample_temperature_histogram()),
        state_of_charge_histogram: Some(crate::test_support::sample_state_of_charge_histogram()),
        ..UsageHistory::default()
    }
}

/// A battery that states neither, and is otherwise complete.
fn without_health_and_use(battery_type: BatteryType) -> Passport {
    let mut p = publishable_battery(battery_type);
    battery_field(&mut p, |b| {
        b.rated_capacity_kwh = Some(60.0);
        b.state_of_health = None;
        b.usage_history = None;
        b.expected_lifetime = None;
    });
    p
}

/// `battery` with `value` at the key `block`, read as a stored battery is.
fn with(p: &mut Passport, block: &str, value: Value) {
    battery_field(p, |b| {
        let mut data = serde_json::to_value(&*b).expect("serialises");
        data[block] = value;
        *b = serde_json::from_value::<BatteryData>(data).expect("a battery");
    });
}

const HEALTH_OF_AN_EV: &str = "/productGroupData/stateOfHealth/socePct";
const USE: [&str; 4] = [
    "/productGroupData/usageHistory/chargeDischargeCycles",
    "/productGroupData/usageHistory/negativeEventsDescription",
    "/productGroupData/usageHistory/temperatureHistogram",
    "/productGroupData/usageHistory/stateOfChargeHistogram",
];

#[test]
fn a_new_battery_publishes_without_its_health_and_its_use() {
    for battery_type in [BatteryType::Ev, BatteryType::Lmt, BatteryType::Industrial] {
        let p = without_health_and_use(battery_type.clone());
        assert_eq!(refusal_paths(&p), Vec::<String>::new(), "{battery_type:?}");
    }
}

#[test]
fn a_status_only_a_used_battery_gets_asks_for_both() {
    for status in [
        BatteryStatus::Repurposed,
        BatteryStatus::ReUsed,
        BatteryStatus::Remanufactured,
        BatteryStatus::Waste,
    ] {
        let mut p = without_health_and_use(BatteryType::Ev);
        battery_field(&mut p, |b| b.battery_status = Some(status.into()));
        assert_eq!(
            refusal_paths(&p),
            [&[HEALTH_OF_AN_EV][..], &USE].concat(),
            "{status:?}"
        );
        battery_field(&mut p, |b| {
            b.usage_history = Some(Box::new(use_history()));
            b.state_of_health = Some(Box::new(
                crate::product_group::StateOfHealth::ElectricVehicle { soce_pct: 81.0 },
            ));
        });
        assert_eq!(refusal_paths(&p), Vec::<String>::new(), "{status:?}");
    }
}

/// Each sign on its own, on a battery whose status is still `original`: one that was used outside
/// the Union and imported, for example. The refusal names the sign.
#[test]
fn each_sign_of_use_asks_for_the_health() {
    let reading = "2027-02-01T00:00:00Z";
    let bin = json!([{ "lowerBound": 0.0, "upperBound": 1.0, "value": 0.5 }]);
    let lifetime = |field: &str, value: Value| {
        let mut lifetime = json!({
            "energyThroughputKwh": 0.0,
            "capacityThroughputAh": 0.0,
            "harmfulEvents": {},
            "fullEquivalentCycles": 0.0
        });
        lifetime[field] = value;
        lifetime
    };
    let signs = [
        (
            "usageHistory",
            json!({ "chargeDischargeCycles": 1 }),
            "usageHistory.chargeDischargeCycles",
        ),
        (
            "usageHistory",
            json!({ "chargingCycles": 1 }),
            "usageHistory.chargingCycles",
        ),
        (
            "usageHistory",
            json!({ "dischargingCycles": 1 }),
            "usageHistory.dischargingCycles",
        ),
        (
            "usageHistory",
            json!({ "negativeEvents": ["a fall"] }),
            "usageHistory.negativeEvents",
        ),
        (
            "usageHistory",
            json!({ "negativeEventsDescription": { "en-IE": "A fall" } }),
            "usageHistory.negativeEventsDescription",
        ),
        (
            "usageHistory",
            json!({ "operatingConditions": [{ "recordedAt": reading }] }),
            "usageHistory.operatingConditions",
        ),
        (
            "usageHistory",
            json!({ "stateOfCharge": [{ "recordedAt": reading, "stateOfChargePct": 0.0 }] }),
            "usageHistory.stateOfCharge",
        ),
        (
            "usageHistory",
            json!({ "temperatureHistogram": { "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": bin } }),
            "usageHistory.temperatureHistogram.bins.value",
        ),
        (
            "usageHistory",
            json!({ "stateOfChargeHistogram": { "rangeUnit": "percent", "valueUnit": "hour", "bins": bin } }),
            "usageHistory.stateOfChargeHistogram.bins.value",
        ),
        (
            "expectedLifetime",
            lifetime("energyThroughputKwh", json!(0.1)),
            "expectedLifetime.energyThroughputKwh",
        ),
        (
            "expectedLifetime",
            lifetime("capacityThroughputAh", json!(0.1)),
            "expectedLifetime.capacityThroughputAh",
        ),
        (
            "expectedLifetime",
            lifetime("harmfulEvents", json!({ "overchargeEvents": 1 })),
            "expectedLifetime.harmfulEvents",
        ),
        (
            "expectedLifetime",
            lifetime("fullEquivalentCycles", json!(0.1)),
            "expectedLifetime.fullEquivalentCycles",
        ),
        (
            "expectedLifetime",
            lifetime("putIntoServiceDate", json!("2026-03-01")),
            "expectedLifetime.putIntoServiceDate",
        ),
    ];
    for sign in dpp_rules::batteries::battery_use::SIGNS_OF_USE {
        assert!(
            signs.iter().any(|(_, _, name)| name == sign),
            "{sign} is not tried"
        );
    }
    for (block, value, name) in signs {
        let mut p = without_health_and_use(BatteryType::Ev);
        with(&mut p, block, value);
        let refused = p.check_mandatory_content().expect_err(name).to_string();
        assert!(
            refused.contains("'stateOfHealth.socePct'"),
            "{name}: {refused}"
        );
        assert!(
            refused.contains(&format!("shows a use: '{name}'")),
            "{name}: {refused}"
        );
    }
}

/// What a management system gives for a battery nobody has used yet, and a maker who puts one into
/// service for their own use.
#[test]
fn counts_of_zero_and_the_placing_date_are_no_use() {
    let mut p = without_health_and_use(BatteryType::Lmt);
    let bins = json!([{ "lowerBound": 0.0, "upperBound": 50.0, "value": 0.0 }]);
    with(
        &mut p,
        "usageHistory",
        json!({
            "chargeDischargeCycles": 0,
            "chargingCycles": 0,
            "dischargingCycles": 0,
            "negativeEvents": [],
            "operatingConditions": [],
            "stateOfCharge": [],
            "temperatureHistogram": { "rangeUnit": "degreeCelsius", "valueUnit": "hour", "bins": bins },
            "stateOfChargeHistogram": { "rangeUnit": "percent", "valueUnit": "hour", "bins": bins }
        }),
    );
    battery_field(&mut p, |b| {
        b.expected_lifetime = Some(Box::new(ExpectedLifetime {
            put_into_service_date: Some(MARCH_2027),
            energy_throughput_kwh: 0.0,
            capacity_throughput_ah: 0.0,
            harmful_events: HarmfulEvents {
                deep_discharge_events: Some(0),
                hours_in_extreme_temperature: Some(0.0),
                ..HarmfulEvents::default()
            },
            full_equivalent_cycles: 0.0,
        }));
    });
    assert_eq!(p.placed_on_market_date, Some(MARCH_2027));
    assert_eq!(refusal_paths(&p), Vec::<String>::new());
}

/// Annex VII Part A items 1 and 4 have no "where possible", so an empty block does not meet them,
/// and neither does an empty list of readings.
#[test]
fn a_used_lmt_battery_states_its_capacity_and_its_self_discharge() {
    let capacity = "/productGroupData/stateOfHealth/remainingCapacityPct";
    let discharge = "/productGroupData/stateOfHealth/selfDischargeRatePctPerMonth";
    let series =
        json!([{ "recordedAt": "2027-02-01T00:00:00Z", "value": 2.0, "unit": "percentPerYear" }]);
    for (health, refused) in [
        (json!({}), vec![capacity, discharge]),
        (
            json!({ "selfDischargeRateSeries": [] }),
            vec![capacity, discharge],
        ),
        (json!({ "remainingCapacityPct": 90.0 }), vec![discharge]),
        (
            json!({ "remainingCapacityAh": 90.0, "selfDischargeRatePctPerMonth": 1.0 }),
            vec![],
        ),
        (
            json!({ "remainingCapacityPct": 90.0, "selfDischargeRateSeries": series }),
            vec![],
        ),
    ] {
        let mut p = without_health_and_use(BatteryType::Lmt);
        battery_field(&mut p, |b| {
            b.battery_status = Some(BatteryStatus::ReUsed.into());
            b.usage_history = Some(Box::new(use_history()));
        });
        let mut block = health.clone();
        block["parameterSet"] = "stationaryOrLmt".into();
        with(&mut p, "stateOfHealth", block);
        assert_eq!(refusal_paths(&p), refused, "{health}");
    }
}

/// The list of the other batteries is not to be filled, new or not, and naming it is refused even
/// where it holds no value.
#[test]
fn a_health_list_of_another_category_is_refused() {
    let list = "/productGroupData/stateOfHealth/parameterSet";
    let capacity = "/productGroupData/stateOfHealth/remainingCapacityPct";
    let ev = json!({ "parameterSet": "electricVehicle", "socePct": 99.0 });
    let empty = json!({ "parameterSet": "stationaryOrLmt" });
    let filled = json!({ "parameterSet": "stationaryOrLmt", "remainingCapacityPct": 90.0 });
    for (battery_type, health, refused) in [
        (BatteryType::Lmt, &ev, vec![HEALTH_OF_AN_EV, list]),
        (BatteryType::Industrial, &ev, vec![HEALTH_OF_AN_EV, list]),
        (BatteryType::Ev, &filled, vec![capacity, list]),
        (BatteryType::Ev, &empty, vec![list]),
        (BatteryType::Ev, &ev, vec![]),
        (BatteryType::Lmt, &empty, vec![]),
    ] {
        let mut p = without_health_and_use(battery_type.clone());
        with(&mut p, "stateOfHealth", health.clone());
        assert_eq!(refusal_paths(&p), refused, "{battery_type:?} with {health}");
    }
}

/// One refusal, which says what waits on the status.
#[test]
fn a_battery_without_a_status_is_asked_for_it_once() {
    let mut p = without_health_and_use(BatteryType::Ev);
    battery_field(&mut p, |b| b.battery_status = None);
    assert_eq!(refusal_paths(&p), ["/productGroupData/batteryStatus"]);
    let refused = p.check_mandatory_content().unwrap_err().to_string();
    assert!(refused.contains("'stateOfHealth.socePct'"), "{refused}");
    assert!(refused.contains("'original' for a new one"), "{refused}");
}

/// A field added to one of the two blocks says whether it shows a use.
#[test]
fn every_field_of_the_two_blocks_is_known_to_the_rule() {
    use dpp_rules::batteries::battery_use::SIGNS_OF_USE;
    let schemas = crate::schemas::VersionedSchemaRegistry::new();
    let (_, schema) = schemas.latest("battery").expect("a battery has a schema");
    let schema: Value = serde_json::from_str(schema).expect("JSON");
    for block in ["usageHistory", "expectedLifetime"] {
        let members = schema["properties"][block]["properties"].as_object();
        for member in members.expect("an object").keys() {
            let path = format!("{block}.{member}");
            assert!(
                path == "expectedLifetime.putIntoServiceDate"
                    || SIGNS_OF_USE.iter().any(|sign| sign.starts_with(&path)),
                "{path}: does it show that a battery has been used?"
            );
        }
    }
}
