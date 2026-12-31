//! What a new battery leaves without a value, and a used one owes.

use super::super::super::battery_facts::BatteryFacts;
use super::super::super::battery_use::BatteryUse;
use super::super::*;
use alloc::vec::Vec;

const CATEGORIES: [&str; 3] = ["ev", "lmt", "industrial"];

/// Data points 68 to 71, by the key that stands for each in the lists below: the first of those
/// that can meet it.
const USE: [&str; 4] = [
    "usageHistory.chargeDischargeCycles",
    "usageHistory.negativeEventsDescription",
    "usageHistory.temperatureHistogram",
    "usageHistory.stateOfChargeHistogram",
];

fn facts(battery_use: BatteryUse) -> BatteryFacts {
    BatteryFacts {
        battery_use,
        ..BatteryFacts::default()
    }
}

/// The fields in `one_by_one` and the first of each group, of those that await a use.
fn points(
    one_by_one: impl Iterator<Item = &'static str>,
    groups: impl Iterator<Item = &'static [&'static str]>,
) -> Vec<&'static str> {
    let mut points: Vec<&str> = one_by_one
        .chain(groups.map(|group| group[0]))
        .filter(|field| awaits_use(field))
        .collect();
    points.sort_by_key(|field| (field.starts_with("usage"), !field.contains("cycle"), *field));
    points
}

fn owed(battery_type: &str, battery_use: BatteryUse) -> Vec<&'static str> {
    let facts = facts(battery_use);
    points(
        mandatory_fields(battery_type, facts),
        mandatory_alternatives(battery_type, facts),
    )
}

fn not_yet_available(battery_type: &str, battery_use: BatteryUse) -> Vec<&'static str> {
    let facts = facts(battery_use);
    points(
        not_yet_available_fields(battery_type, facts),
        not_yet_available_alternatives(battery_type, facts),
    )
}

/// What a battery of this category owes once it is used: Annex VII Part A for its health, and the
/// four points of its use.
fn once_used(battery_type: &str) -> Vec<&'static str> {
    let health: &[&str] = match battery_type {
        "ev" => &["stateOfHealth.socePct"],
        "lmt" => &[
            "stateOfHealth.remainingCapacityPct",
            "stateOfHealth.selfDischargeRatePctPerMonth",
        ],
        _ => &[],
    };
    let mut points: Vec<&str> = health.iter().copied().chain(USE).collect();
    points.sort_by_key(|field| (field.starts_with("usage"), !field.contains("cycle"), *field));
    points
}

#[test]
fn a_used_battery_owes_its_health_and_its_use() {
    for category in CATEGORIES {
        assert_eq!(owed(category, BatteryUse::Used), once_used(category));
        assert!(not_yet_available(category, BatteryUse::Used).is_empty());
    }
}

#[test]
fn a_new_battery_is_told_what_is_not_yet_available_and_owes_none_of_it() {
    for category in CATEGORIES {
        assert!(owed(category, BatteryUse::New).is_empty(), "{category}");
        assert_eq!(
            not_yet_available(category, BatteryUse::New),
            once_used(category)
        );
    }
}

/// Without a status nobody can say that the battery is new, and nobody can say that it is not.
#[test]
fn a_battery_without_a_status_is_asked_for_it() {
    for category in CATEGORIES {
        assert!(owed(category, BatteryUse::NotStated).is_empty());
        assert!(not_yet_available(category, BatteryUse::NotStated).is_empty());
        let waiting = undetermined_fields(category, facts(BatteryUse::NotStated))
            .filter(|(_, fact)| *fact == MissingFact::Status)
            .map(|(field, _)| field);
        let waiting: Vec<&str> = waiting.collect();
        for field in once_used(category) {
            assert!(waiting.contains(&field), "{category}: {field}");
        }
        assert!(waiting.iter().all(|field| awaits_use(field)));
    }
}

/// The two lists of Annex VII Part A exclude each other, and what the annex or the guidance
/// makes conditional is so for a new battery and for a used one.
#[test]
fn each_category_has_its_own_list_of_health_values() {
    for battery_use in [BatteryUse::New, BatteryUse::Used, BatteryUse::NotStated] {
        let ask = |field, category| annex_xiii_requirement(field, category, facts(battery_use));
        for category in ["lmt", "industrial"] {
            assert_eq!(
                ask("stateOfHealth.socePct", category),
                Requirement::NotApplicable
            );
        }
        for field in [
            "stateOfHealth.remainingCapacityPct",
            "stateOfHealth.remainingCapacityAh",
            "stateOfHealth.remainingPowerCapabilityPct",
            "stateOfHealth.remainingPowerCapabilityW",
            "stateOfHealth.remainingRoundTripEfficiencyPct",
            "stateOfHealth.selfDischargeRatePctPerMonth",
            "stateOfHealth.selfDischargeRateSeries",
            "stateOfHealth.ohmicResistanceMohm",
        ] {
            assert_eq!(ask(field, "ev"), Requirement::NotApplicable, "{field}");
            assert_eq!(
                ask(field, "industrial"),
                Requirement::Conditional,
                "{field}"
            );
        }
        for where_possible in [
            "stateOfHealth.remainingPowerCapabilityPct",
            "stateOfHealth.remainingRoundTripEfficiencyPct",
            "stateOfHealth.ohmicResistanceMohm",
        ] {
            assert_eq!(ask(where_possible, "lmt"), Requirement::Conditional);
        }
    }
}

/// Data points 51 to 60 have no footnote for a new battery.
#[test]
fn a_new_battery_owes_its_measured_figures() {
    let measured = |battery_use| {
        mandatory_fields("ev", facts(battery_use))
            .filter(|field| field.starts_with("dynamicPerformance."))
            .count()
    };
    assert_eq!(measured(BatteryUse::New), 8);
    assert_eq!(measured(BatteryUse::Used), 8);
}

#[test]
fn a_use_is_shown_before_a_status_is_asked_for() {
    assert_eq!(BatteryUse::shown(true, false), BatteryUse::New);
    assert_eq!(BatteryUse::shown(true, true), BatteryUse::Used);
    assert_eq!(BatteryUse::shown(false, true), BatteryUse::Used);
    assert_eq!(BatteryUse::shown(false, false), BatteryUse::NotStated);
}
