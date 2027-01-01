//! The restricted-level elements: the battery's res1, res2 and res3 data, and the res3
//! elements of each subgroup.

use dpp_domain::{BatteryData, DynamicPerformance, StateOfHealth, UsageHistory};
use serde_json::{Value, json};

use super::draft::Draft;
use super::{AccessLevel, ProjectionError, Subgroup, values, vocabulary};

const NOT_RECORDED: &str = "the measured figure is not recorded for this battery";
const NO_HISTOGRAM: &str =
    "no histogram is recorded for this battery, and the dated readings are never turned into bins";

/// Emit the restricted elements of the battery, then the res3 elements of `subgroup`.
pub(super) fn emit(
    draft: &mut Draft,
    battery: &BatteryData,
    subgroup: Subgroup,
) -> Result<(), ProjectionError> {
    draft.put_text(
        AccessLevel::Res1,
        "detailedComposition",
        battery.detailed_composition.as_ref(),
        false,
        "the detailed composition is not recorded",
    );
    draft.put_documents(
        AccessLevel::Res1,
        "sparePartReplacementDetails",
        battery.spare_parts_document.as_ref(),
    );
    draft.put_documents(
        AccessLevel::Res1,
        "dismantlingInformation",
        battery.dismantling_information_document.as_ref(),
    );
    draft.put_documents(
        AccessLevel::Res1,
        "safetyMeasures",
        battery.safety_measures_document.as_ref(),
    );
    draft.put_documents(
        AccessLevel::Res2,
        "complianceTestReportResults",
        battery.test_report_document.as_ref(),
    );
    res3_battery(draft, battery)?;
    res3_subgroup(draft, battery, subgroup)?;
    Ok(())
}

fn res3_battery(draft: &mut Draft, battery: &BatteryData) -> Result<(), ProjectionError> {
    let level = AccessLevel::Res3;
    let performance = battery.dynamic_performance.as_deref();
    draft.put_unit(
        level,
        "roundTripEnergyEfficiency",
        vocabulary::PERCENT,
        performance.and_then(|p| p.round_trip_efficiency_pct),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "roundTripEnergyEfficiencyFade",
        vocabulary::PERCENT,
        performance.and_then(|p| p.round_trip_efficiency_fade_pct),
        NOT_RECORDED,
    );
    draft.put(
        level,
        "batteryStatus",
        battery
            .battery_status
            .map(|status| vocabulary::battery_status(status.value()))
            .transpose()?
            .map(Value::from),
        "the battery's status (original, re-used, repurposed, remanufactured or waste) is not recorded",
    );
    // The model states each count as an array, and core as one number. The dated readings
    // beside the histograms are never turned into bins, and a full cycle count is never
    // split into the two counts.
    let usage: Option<&UsageHistory> = battery.usage_history.as_deref();
    draft.put(
        level,
        "numberOfChargingCycles",
        usage
            .and_then(|u| u.charging_cycles)
            .map(|cycles| json!([cycles])),
        "the number of charging cycles is not recorded as a count of its own",
    );
    draft.put(
        level,
        "numberOfDischargingCycles",
        usage
            .and_then(|u| u.discharging_cycles)
            .map(|cycles| json!([cycles])),
        "the number of discharging cycles is not recorded as a count of its own",
    );
    // The legacy list of texts records no language and is never read as the one text.
    draft.put_text(
        level,
        "negativeEvents",
        usage.and_then(|u| u.negative_events_description.as_ref()),
        usage.is_some_and(|u| u.negative_events.as_ref().is_some_and(|e| !e.is_empty())),
        "no negative events are recorded",
    );
    draft.put(
        level,
        "environmentalConditionHistogramSet",
        usage
            .and_then(|u| u.temperature_histogram.as_ref())
            .map(values::temperature_histogram_set)
            .transpose()?,
        NO_HISTOGRAM,
    );
    draft.put(
        level,
        "stateOfChargeHistogram",
        usage
            .and_then(|u| u.state_of_charge_histogram.as_ref())
            .map(|histogram| values::histogram(histogram.histogram()).map(|bins| json!([bins])))
            .transpose()?,
        NO_HISTOGRAM,
    );
    Ok(())
}

/// The res3 elements every subgroup states, from the measured performance, and then
/// the state-of-health set the subgroup's model uses.
fn res3_subgroup(
    draft: &mut Draft,
    battery: &BatteryData,
    subgroup: Subgroup,
) -> Result<(), ProjectionError> {
    let level = AccessLevel::Res3;
    let p: Option<&DynamicPerformance> = battery.dynamic_performance.as_deref();
    draft.put_unit(
        level,
        "ratedCapacity",
        vocabulary::AMPERE_HOUR,
        p.and_then(|p| p.rated_capacity_ah),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "capacityFade",
        vocabulary::PERCENT,
        p.and_then(|p| p.capacity_fade_pct),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "powerCapability",
        vocabulary::WATT,
        p.and_then(|p| p.power_w),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "powerFade",
        vocabulary::PERCENT,
        p.and_then(|p| p.power_fade_pct),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "internalResistance",
        vocabulary::OHM,
        p.and_then(|p| p.internal_resistance_mohm)
            .map(values::ohms_from_milliohms),
        NOT_RECORDED,
    );
    draft.put_unit(
        level,
        "internalResistanceIncrease",
        vocabulary::PERCENT,
        p.and_then(|p| p.internal_resistance_increase_pct),
        NOT_RECORDED,
    );
    draft.put_cycles(
        level,
        "expectedLifetimeCyclesRest",
        p.and_then(|p| p.expected_lifetime_cycles),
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
                Some(StateOfHealth::ElectricVehicle { soce_pct }) => Some(*soce_pct),
                _ => None,
            };
            draft.put_unit(
                level,
                "stateOfCertifiedEnergy",
                vocabulary::PERCENT,
                certified,
                health_reason(
                    health,
                    Subgroup::Evb,
                    "the state of certified energy is not recorded",
                ),
            );
        }
        Subgroup::Ind | Subgroup::Lmt => {
            let (efficiency, ohmic, capacity, power, series) = match health {
                Some(StateOfHealth::StationaryOrLmt {
                    remaining_capacity_ah,
                    remaining_power_capability_w,
                    remaining_round_trip_efficiency_pct,
                    self_discharge_rate_series,
                    ohmic_resistance_mohm,
                    ..
                }) => (
                    *remaining_round_trip_efficiency_pct,
                    *ohmic_resistance_mohm,
                    *remaining_capacity_ah,
                    *remaining_power_capability_w,
                    self_discharge_rate_series
                        .as_deref()
                        .filter(|series| !series.is_empty()),
                ),
                _ => (None, None, None, None, None),
            };
            let subgroup_reason = |missing| health_reason(health, subgroup, missing);
            // The model states these two in ampere hours and in watts, and only the values
            // stored in those units are emitted. A percentage is never turned into one: that
            // would need a rated figure measured under the same conditions, which nothing in
            // a passport shows.
            draft.put_unit(
                level,
                "remainingCapacity",
                vocabulary::AMPERE_HOUR,
                capacity,
                subgroup_reason(
                    "the remaining capacity is not recorded in ampere hours, and is never computed from the percentage",
                ),
            );
            draft.put_unit(
                level,
                "remainingPowerCapability",
                vocabulary::WATT,
                power,
                subgroup_reason(
                    "the remaining power capability is not recorded in watts, and is never computed from the percentage",
                ),
            );
            draft.put_unit(
                level,
                "remainingRoundTripEfficiency",
                vocabulary::PERCENT,
                efficiency,
                subgroup_reason("the remaining round-trip efficiency is not recorded"),
            );
            draft.put_unit(
                level,
                "ohmicResistance",
                vocabulary::OHM,
                ohmic.map(values::ohms_from_milliohms),
                subgroup_reason("the ohmic resistance is not recorded"),
            );
            // The dated series, in the model's yearly unit; the current rate beside it is
            // not turned into a set of one.
            let set = series
                .map(values::self_discharging_rate_set)
                .transpose()?
                .flatten();
            draft.put(
                level,
                "selfDischargingRateSet",
                set,
                if series.is_some() {
                    values::NOT_FINITE
                } else {
                    subgroup_reason("no dated self-discharge rate is recorded")
                },
            );
        }
    }
    Ok(())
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
