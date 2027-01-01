//! Battery Annex VII: the Part A state-of-health lists and the Part B expected
//! lifetime items, and which reader each reaches.

// ── Annex VII Part A state of health ─────────────────────────────────────────

#[test]
fn state_of_health_round_trips_both_annex_vii_parameter_sets() {
    use crate::product_group::StateOfHealth;

    let ev = StateOfHealth::ElectricVehicle { soce_pct: 92.5 };
    let json = serde_json::to_value(&ev).unwrap();
    assert_eq!(json["parameterSet"], "electricVehicle");
    assert_eq!(json["socePct"], 92.5);
    // SOCE is the only Annex VII Part A parameter for EV batteries.
    assert_eq!(json.as_object().unwrap().len(), 2);
    assert_eq!(serde_json::from_value::<StateOfHealth>(json).unwrap(), ev);

    let stationary = StateOfHealth::StationaryOrLmt {
        remaining_capacity_pct: Some(88.0),
        remaining_capacity_ah: None,
        remaining_power_capability_pct: None,
        remaining_power_capability_w: None,
        remaining_round_trip_efficiency_pct: Some(94.0),
        self_discharge_rate_pct_per_month: Some(1.5),
        self_discharge_rate_series: None,
        ohmic_resistance_mohm: None,
    };
    let json = serde_json::to_value(&stationary).unwrap();
    assert_eq!(json["parameterSet"], "stationaryOrLmt");
    // An item that is not stated is omitted rather than serialised as null.
    assert_eq!(json["remainingCapacityPct"], 88.0);
    assert_eq!(json["selfDischargeRatePctPerMonth"], 1.5);
    assert!(json.get("remainingPowerCapabilityPct").is_none());
    assert!(json.get("ohmicResistanceMohm").is_none());
    // The measured values and the series beside the percentages are omitted the same way.
    for key in [
        "remainingCapacityAh",
        "remainingPowerCapabilityW",
        "selfDischargeRateSeries",
    ] {
        assert!(json.get(key).is_none(), "{key}");
    }
    assert_eq!(
        serde_json::from_value::<StateOfHealth>(json).unwrap(),
        stationary
    );
}

#[test]
fn a_new_battery_states_no_figure_that_has_not_been_measured() {
    use crate::product_group::StateOfHealth;

    // A stationary or LMT battery that has just been made has no remaining capacity and no
    // self-discharge rate yet, and is not made to invent them.
    let new = serde_json::json!({ "parameterSet": "stationaryOrLmt" });
    let read: StateOfHealth = serde_json::from_value(new.clone()).expect("reads");
    assert_eq!(serde_json::to_value(read).unwrap(), new);

    // The certified energy is the one figure of an electric-vehicle battery.
    let missing_soce = serde_json::json!({ "parameterSet": "electricVehicle" });
    assert!(serde_json::from_value::<StateOfHealth>(missing_soce).is_err());
}

#[test]
fn state_of_health_is_withheld_from_authorities() {
    // Annex XIII point 4(b) puts state of health in the individual-battery set,
    // which Art. 77(2)(b) does not grant to notified bodies or market
    // surveillance. Before this change the field was unclassified and therefore
    // public — this asserts the classification, through the catalog.
    use crate::catalog::ProductGroupCatalog;
    use crate::disclosure::{CredentialRole, Disclosure};
    use crate::product_group::ProductGroup;

    let catalog = ProductGroupCatalog::new();
    let battery = catalog.get("battery").expect("battery in catalog");
    for field in ["stateOfHealth", "sohMethodology"] {
        assert_eq!(
            battery.disclosure.get(field),
            Some(&Disclosure::Individual),
            "{field} must be individual-battery data"
        );
    }
    let reads = |role| {
        let classes = ProductGroup::Battery.classes_for(&role);
        classes.contains(Disclosure::Individual)
    };
    assert!(!reads(CredentialRole::MarketSurveillanceAuthority));
    assert!(reads(CredentialRole::Purchaser));
}

// ── Annex VII Part B expected lifetime ───────────────────────────────────────

#[test]
fn expected_lifetime_round_trips_with_illustrative_harmful_events() {
    use crate::product_group::{ExpectedLifetime, HarmfulEvents};

    let lifetime = ExpectedLifetime {
        put_into_service_date: chrono::NaiveDate::from_ymd_opt(2027, 3, 1),
        energy_throughput_kwh: 12_500.0,
        capacity_throughput_ah: 48_000.0,
        harmful_events: HarmfulEvents {
            deep_discharge_events: Some(4),
            hours_in_extreme_temperature: Some(31.5),
            // Annex VII Part B item 4 lists its examples "such as", so an
            // untracked one is an omission, not a malformed record.
            hours_charging_in_extreme_temperature: None,
            ..HarmfulEvents::default()
        },
        full_equivalent_cycles: 812.0,
    };

    let json = serde_json::to_value(&lifetime).unwrap();
    assert_eq!(json["energyThroughputKwh"], 12_500.0);
    assert_eq!(json["capacityThroughputAh"], 48_000.0);
    assert_eq!(json["fullEquivalentCycles"], 812.0);
    assert_eq!(json["harmfulEvents"]["deepDischargeEvents"], 4);
    assert!(
        json["harmfulEvents"]
            .get("hoursChargingInExtremeTemperature")
            .is_none(),
        "an untracked harmful event is omitted, not null"
    );
    assert_eq!(
        serde_json::from_value::<ExpectedLifetime>(json).unwrap(),
        lifetime
    );
}

#[test]
fn part_b_unconditional_items_are_required() {
    use crate::product_group::ExpectedLifetime;

    // Only item 1's "date of putting into service" is qualified ("where
    // appropriate"). Items 2, 3 and 5 are unconditional.
    let missing_throughput = serde_json::json!({
        "capacityThroughputAh": 1.0,
        "harmfulEvents": {},
        "fullEquivalentCycles": 1.0,
    });
    assert!(serde_json::from_value::<ExpectedLifetime>(missing_throughput).is_err());

    let minimal = serde_json::json!({
        "energyThroughputKwh": 1.0,
        "capacityThroughputAh": 1.0,
        "harmfulEvents": {},
        "fullEquivalentCycles": 1.0,
    });
    assert!(serde_json::from_value::<ExpectedLifetime>(minimal).is_ok());
}

#[test]
fn measured_lifetime_is_individual_but_the_design_figure_stays_public() {
    // Annex XIII point 1(j) makes the model-level "expected battery lifetime
    // expressed in cycles" public; point 4(d) restricts the measured per-item
    // use data to persons with a legitimate interest. Two different fields,
    // two different classes — collapsing them would either hide a public figure
    // or publish an individual battery's usage history.
    use crate::catalog::ProductGroupCatalog;
    use crate::disclosure::{CredentialRole, Disclosure};
    use crate::product_group::ProductGroup;

    let catalog = ProductGroupCatalog::new();
    let battery = catalog.get("battery").expect("battery in catalog");

    assert_eq!(
        battery.disclosure.get("expectedLifetime"),
        Some(&Disclosure::Individual),
        "measured Part B data is Annex XIII point 4(d)"
    );
    assert_eq!(
        battery.disclosure.get("expectedLifetimeCycles"),
        None,
        "the model-level design figure is public under Annex XIII point 1(j)"
    );
    let reads = |role| {
        let classes = ProductGroup::Battery.classes_for(&role);
        classes.contains(Disclosure::Individual)
    };
    assert!(!reads(CredentialRole::MarketSurveillanceAuthority));
    assert!(reads(CredentialRole::Purchaser));
}
