//! The restricted-level elements: the battery's res1, res2 and res3 data, and the res3
//! elements of each subgroup.

use dpp_domain::{BatteryData, DynamicPerformance, StateOfHealth};
use serde_json::{Value, json};

use super::draft::Draft;
use super::{AccessLevel, ProjectionError, Subgroup, values, vocabulary};

const NO_LANGUAGE: &str =
    "the model keys this text by language, and core records no language for its text";
const TYPED_RESOURCE: &str = "the model asks for a typed resource with a content type and a link, and core records no such resource";
const NOT_RECORDED: &str = "the measured figure is not recorded for this battery";

/// Emit the restricted elements of the battery, then the res3 elements of `subgroup`.
pub(super) fn emit(
    draft: &mut Draft,
    battery: &BatteryData,
    subgroup: Subgroup,
) -> Result<(), ProjectionError> {
    draft.omit(AccessLevel::Res1, "detailedComposition", NO_LANGUAGE);
    draft.omit(
        AccessLevel::Res1,
        "sparePartReplacementDetails",
        TYPED_RESOURCE,
    );
    draft.omit(AccessLevel::Res1, "dismantlingInformation", TYPED_RESOURCE);
    draft.omit(AccessLevel::Res1, "safetyMeasures", TYPED_RESOURCE);
    draft.omit(
        AccessLevel::Res2,
        "complianceTestReportResults",
        TYPED_RESOURCE,
    );
    res3_battery(draft, battery)?;
    res3_subgroup(draft, battery, subgroup);
    Ok(())
}

fn res3_battery(draft: &mut Draft, battery: &BatteryData) -> Result<(), ProjectionError> {
    let level = AccessLevel::Res3;
    let performance = battery.dynamic_performance.as_deref();
    draft.put(
        level,
        "roundTripEnergyEfficiency",
        performance
            .and_then(|p| p.round_trip_efficiency_pct)
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "roundTripEnergyEfficiencyFade",
        performance
            .and_then(|p| p.round_trip_efficiency_fade_pct)
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "batteryStatus",
        battery
            .battery_status
            .as_ref()
            .map(vocabulary::battery_status)
            .transpose()?
            .map(Value::from),
        "the battery's status (original, re-used, repurposed, remanufactured or waste) is not recorded",
    );
    draft.omit(
        level,
        "numberOfChargingCycles",
        "core holds one cycle count, and the model asks for the charging and the discharging counts separately",
    );
    draft.omit(
        level,
        "numberOfDischargingCycles",
        "core holds one cycle count, and the model asks for the charging and the discharging counts separately",
    );
    draft.omit(level, "negativeEvents", NO_LANGUAGE);
    draft.omit(
        level,
        "environmentalConditionHistogramSet",
        "core holds dated readings, and the model asks for histogram bins",
    );
    draft.omit(
        level,
        "stateOfChargeHistogram",
        "core holds dated readings, and the model asks for histogram bins",
    );
    Ok(())
}

/// The res3 elements every subgroup states, from the measured performance, and then
/// the state-of-health set the subgroup's model uses.
fn res3_subgroup(draft: &mut Draft, battery: &BatteryData, subgroup: Subgroup) {
    let level = AccessLevel::Res3;
    let p: Option<&DynamicPerformance> = battery.dynamic_performance.as_deref();
    draft.put(
        level,
        "ratedCapacity",
        p.and_then(|p| p.rated_capacity_ah)
            .map(|ah| values::unit(vocabulary::AMPERE_HOUR, ah)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "capacityFade",
        p.and_then(|p| p.capacity_fade_pct)
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "powerCapability",
        p.and_then(|p| p.power_w)
            .map(|watts| values::unit(vocabulary::WATT, watts)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "powerFade",
        p.and_then(|p| p.power_fade_pct)
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "internalResistance",
        p.and_then(|p| p.internal_resistance_mohm)
            .map(|mohm| values::unit(vocabulary::OHM, values::ohms_from_milliohms(mohm))),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "internalResistanceIncrease",
        p.and_then(|p| p.internal_resistance_increase_pct)
            .map(|pct| values::unit(vocabulary::PERCENT, pct)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "expectedLifetimeCyclesRest",
        p.and_then(|p| p.expected_lifetime_cycles)
            .map(|cycles| json!(cycles)),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "expectedLifetimeYears",
        p.and_then(|p| p.expected_lifetime_years)
            .and_then(values::whole_years)
            .map(|years| json!(years)),
        "the expected lifetime is not recorded as a whole number of years",
    );

    let health: Option<&StateOfHealth> = battery.state_of_health.as_deref();
    match subgroup {
        Subgroup::Evb => {
            let certified = match health {
                Some(StateOfHealth::ElectricVehicle { soce_pct }) => {
                    Some(values::unit(vocabulary::PERCENT, *soce_pct))
                }
                _ => None,
            };
            draft.put(
                level,
                "stateOfCertifiedEnergy",
                certified,
                health_reason(
                    health,
                    Subgroup::Evb,
                    "the state of certified energy is not recorded",
                ),
            );
        }
        Subgroup::Ind | Subgroup::Lmt => {
            let (efficiency, ohmic) = match health {
                Some(StateOfHealth::StationaryOrLmt {
                    remaining_round_trip_efficiency_pct,
                    ohmic_resistance_mohm,
                    ..
                }) => (*remaining_round_trip_efficiency_pct, *ohmic_resistance_mohm),
                _ => (None, None),
            };
            let subgroup_reason = |missing| health_reason(health, subgroup, missing);
            // The model states these two in ampere hours and in watts. Core holds each as a
            // percentage, and turning a percentage into the stated unit would need a rated
            // figure this projection does not take from the passport.
            draft.omit(
                level,
                "remainingCapacity",
                "core holds the remaining capacity as a percentage, and the model asks for ampere hours",
            );
            draft.omit(
                level,
                "remainingPowerCapability",
                "core holds the remaining power capability as a percentage, and the model asks for watts",
            );
            draft.put(
                level,
                "remainingRoundTripEfficiency",
                efficiency.map(|pct| values::unit(vocabulary::PERCENT, pct)),
                subgroup_reason("the remaining round-trip efficiency is not recorded"),
            );
            draft.put(
                level,
                "ohmicResistance",
                ohmic.map(|mohm| values::unit(vocabulary::OHM, values::ohms_from_milliohms(mohm))),
                subgroup_reason("the ohmic resistance is not recorded"),
            );
            draft.omit(
                level,
                "selfDischargingRateSet",
                "core holds one self-discharge rate per month, and the model asks for a dated set of rates in a yearly unit",
            );
        }
    }
}

/// Why a state-of-health element is absent: no set is recorded, the recorded set
/// belongs to another subgroup, or the set is the subgroup's but the figure is not
/// in it.
fn health_reason(
    health: Option<&StateOfHealth>,
    subgroup: Subgroup,
    missing: &'static str,
) -> &'static str {
    let matches = match health {
        None => return "the state of health is not recorded",
        Some(StateOfHealth::ElectricVehicle { .. }) => subgroup == Subgroup::Evb,
        Some(StateOfHealth::StationaryOrLmt { .. }) => subgroup != Subgroup::Evb,
    };
    if matches {
        missing
    } else {
        "the state of health recorded belongs to another battery category's parameter set"
    }
}
