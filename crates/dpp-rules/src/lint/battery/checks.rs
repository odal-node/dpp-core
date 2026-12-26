//! Plausibility checks on a battery's declared facts.

use alloc::{format, string::String, vec::Vec};

use super::super::{LintFinding, LintSeverity};

/// Borrowing view over the battery fields these lints inspect.
#[derive(Debug, Clone, Copy)]
pub struct BatteryLintInput<'a> {
    pub nominal_voltage_v: f64,
    pub nominal_capacity_ah: f64,
    pub rated_energy_wh: Option<f64>,
    pub rated_capacity_kwh: Option<f64>,
    /// What is left, as a percentage of the rated capacity.
    pub remaining_capacity_pct: Option<f64>,
    /// What is left, in ampere-hours.
    pub remaining_capacity_ah: Option<f64>,
    /// What is lost, as a percentage of the original rated capacity.
    pub capacity_fade_pct: Option<f64>,
    /// The rated capacity as measured, the dynamic counterpart of `nominal_capacity_ah`.
    pub rated_capacity_ah: Option<f64>,
    pub operating_temp_min_c: Option<f64>,
    pub operating_temp_max_c: Option<f64>,
    /// Unix seconds. `None` when the passport carries no manufacturing date.
    pub manufacturing_date_unix: Option<i64>,
    /// Unix seconds "now" — this crate has no clock, so the caller supplies it.
    pub as_of_unix: i64,
    pub cathode_material_pct: &'a [f64],
    pub anode_material_pct: &'a [f64],
    pub electrolyte_material_pct: &'a [f64],
}

/// Whether a deviation is within the tolerance for it. One that was computed can miss the edge by
/// a rounding error, which is no reason to ask.
fn is_within(deviation: f64, tolerance: f64) -> bool {
    deviation <= tolerance + 1e-9
}

const ENERGY_CAPACITY_TOLERANCE_PCT: f64 = 20.0;

/// Physics check: energy (Wh) = voltage (V) × capacity (Ah). A declared
/// `ratedEnergyWh` more than `ENERGY_CAPACITY_TOLERANCE_PCT` away from the
/// V×Ah product is more likely a data-entry error than a real spec — though a
/// generous tolerance is kept since manufacturers sometimes rate energy at
/// average (not nominal) discharge voltage, hence `Notice` not `Warning`.
///
/// Where `ratedEnergyWh` is absent, `ratedCapacityKwh` is the declared energy. Where
/// both are there, [`rated_capacity_kwh_wh_mismatch`] compares them with each other.
#[must_use]
pub fn energy_capacity_mismatch(input: &BatteryLintInput<'_>) -> Option<LintFinding> {
    let (field, declared) = match (input.rated_energy_wh, input.rated_capacity_kwh) {
        (Some(wh), _) => ("ratedEnergyWh", wh),
        (None, Some(kwh)) => ("ratedCapacityKwh", kwh * 1000.0),
        (None, None) => return None,
    };
    let computed = input.nominal_voltage_v * input.nominal_capacity_ah;
    if !declared.is_finite() || !computed.is_finite() || computed <= 0.0 {
        return None;
    }
    let deviation_pct = ((declared - computed).abs() / computed) * 100.0;
    if is_within(deviation_pct, ENERGY_CAPACITY_TOLERANCE_PCT) {
        return None;
    }
    Some(LintFinding {
        code: "battery.energy_capacity_mismatch",
        field,
        severity: LintSeverity::Notice,
        message: format!(
            "{field} ({declared:.1} Wh) differs from nominalVoltageV × nominalCapacityAh \
             ({computed:.1} Wh) by {deviation_pct:.0}% — intended?"
        ),
    })
}

const CAPACITY_UNIT_TOLERANCE_PCT: f64 = 5.0;

/// Unit-conversion check: `ratedCapacityKwh × 1000` and `ratedEnergyWh`
/// describe the same physical quantity in different units and should match
/// closely — unlike the voltage×capacity estimate above, there is no
/// legitimate reason for these two to diverge by more than rounding.
#[must_use]
pub fn rated_capacity_kwh_wh_mismatch(input: &BatteryLintInput<'_>) -> Option<LintFinding> {
    let kwh = input.rated_capacity_kwh?;
    let wh = input.rated_energy_wh?;
    if !kwh.is_finite() || !wh.is_finite() {
        return None;
    }
    let computed_wh = kwh * 1000.0;
    if computed_wh <= 0.0 {
        return None;
    }
    let deviation_pct = ((wh - computed_wh).abs() / computed_wh) * 100.0;
    if is_within(deviation_pct, CAPACITY_UNIT_TOLERANCE_PCT) {
        return None;
    }
    Some(LintFinding {
        code: "battery.rated_capacity_kwh_wh_mismatch",
        field: "ratedCapacityKwh",
        severity: LintSeverity::Warning,
        message: format!(
            "ratedCapacityKwh ({kwh:.3} kWh = {computed_wh:.1} Wh) does not match ratedEnergyWh \
             ({wh:.1} Wh) — intended?"
        ),
    })
}

/// In percentage points, and our own choice. No act states one. Two measurements of a battery
/// differ with temperature, current and day, and this leaves room for that.
const REMAINING_CAPACITY_TOLERANCE_POINTS: f64 = 5.0;

/// Whether two percentages fit.
fn fits(one: f64, other: f64) -> bool {
    is_within((one - other).abs(), REMAINING_CAPACITY_TOLERANCE_POINTS)
}

/// What is left and what is lost are shares of one amount. Regulation (EU) 2023/1542,
/// Annex IV (2), defines capacity fade as the decrease "with respect to the original
/// rated capacity", so the two add up to about 100%. The annex is for LMT batteries, electric
/// vehicle batteries and industrial batteries of more than 2 kWh. Another battery owes neither
/// value, and one that states both is read by the same definition.
///
/// ✅ COMPLIANCE-PIN: EU 2023/1542, Annex IV (2), read in the consolidated text of
/// 31.7.2025 on 2026-12-25. It names no tolerance.
///
/// `Notice`, because nothing in a passport shows that the two were measured on the same
/// day and under the same conditions.
///
/// The message names the two fields and repeats no value. The values are of one battery, and
/// Annex XIII, point 4, keeps them from the public and from authorities. More people may read
/// a finding.
#[must_use]
pub fn remaining_capacity_fade_mismatch(input: &BatteryLintInput<'_>) -> Option<LintFinding> {
    let left = input.remaining_capacity_pct?;
    let lost = input.capacity_fade_pct?;
    let total = left + lost;
    if !total.is_finite() || fits(total, 100.0) {
        return None;
    }
    Some(LintFinding {
        code: "battery.remaining_capacity_fade_mismatch",
        field: "stateOfHealth.remainingCapacityPct",
        severity: LintSeverity::Notice,
        message: String::from(
            "remainingCapacityPct and capacityFadePct do not add up to about 100% — intended?",
        ),
    })
}

/// The remaining capacity stated twice: as a percentage, and in ampere-hours. The ampere-hours
/// are taken as a share of `ratedCapacityAh`. Where that is absent there is nothing to compare
/// with: capacity fade is defined by the rated capacity, and the Regulation has no nominal one.
///
/// `ratedCapacityAh` is a measured value. If it was measured on the battery as it is now, it is
/// about the same amount as what remains, and the percentage is of an earlier one that the
/// passport does not state. So ampere-hours that fit either are not asked about.
///
/// A `Notice` that repeats no value, for the same reasons as [`remaining_capacity_fade_mismatch`].
#[must_use]
pub fn remaining_capacity_ah_mismatch(input: &BatteryLintInput<'_>) -> Option<LintFinding> {
    let left = input.remaining_capacity_pct?;
    let left_ah = input.remaining_capacity_ah?;
    let rated = input.rated_capacity_ah?;
    if !left.is_finite() || !left_ah.is_finite() || !rated.is_finite() || rated <= 0.0 {
        return None;
    }
    let share = left_ah / rated * 100.0;
    if fits(share, left) || fits(share, 100.0) {
        return None;
    }
    Some(LintFinding {
        code: "battery.remaining_capacity_ah_mismatch",
        field: "stateOfHealth.remainingCapacityPct",
        severity: LintSeverity::Notice,
        message: String::from(
            "remainingCapacityPct is not the share that remainingCapacityAh is of \
             ratedCapacityAh — intended?",
        ),
    })
}

const MATERIAL_SUM_TOLERANCE_PCT: f64 = 2.0;

fn material_sum_finding(field: &'static str, pcts: &[f64]) -> Option<LintFinding> {
    if pcts.is_empty() {
        return None;
    }
    let (within_tolerance, total) =
        crate::common::numeric::sums_to(pcts.iter().copied(), 100.0, MATERIAL_SUM_TOLERANCE_PCT);
    if !total.is_finite() || within_tolerance {
        return None;
    }
    Some(LintFinding {
        code: "battery.material_composition_sum",
        field,
        severity: LintSeverity::Warning,
        message: format!(
            "{field} weightPct entries sum to {total:.1}%, expected ~100% — intended?"
        ),
    })
}

/// Sum-consistency check: `cathodeMaterial`, `anodeMaterial`, and
/// `electrolyteMaterial` are each declared as a `weightPct` breakdown of that
/// component — none of the three currently have a hard schema or cross-field
/// gate requiring them to sum to 100%. Fires independently per list, so 0–3
/// findings can result from one call.
#[must_use]
pub fn material_composition_sums(input: &BatteryLintInput<'_>) -> Vec<LintFinding> {
    [
        ("cathodeMaterial", input.cathode_material_pct),
        ("anodeMaterial", input.anode_material_pct),
        ("electrolyteMaterial", input.electrolyte_material_pct),
    ]
    .into_iter()
    .filter_map(|(field, pcts)| material_sum_finding(field, pcts))
    .collect()
}

/// Cross-field ordering: a declared manufacturing date after "now" cannot be
/// correct — the battery hasn't been made yet.
#[must_use]
pub fn manufacturing_date_in_future(input: &BatteryLintInput<'_>) -> Option<LintFinding> {
    let mfg = input.manufacturing_date_unix?;
    if mfg <= input.as_of_unix {
        return None;
    }
    Some(LintFinding {
        code: "battery.manufacturing_date_in_future",
        field: "manufacturingDate",
        severity: LintSeverity::Warning,
        message: String::from("manufacturingDate is in the future — intended?"),
    })
}

const OPERATING_TEMP_MIN_PLAUSIBLE_C: f64 = -60.0;
const OPERATING_TEMP_MAX_PLAUSIBLE_C: f64 = 150.0;

/// Range plausibility: no commercial battery chemistry operates outside
/// roughly -60°C to 150°C. A declared bound beyond that is far more likely a
/// unit slip (e.g. Fahrenheit entered as Celsius) than a real spec. Distinct
/// from [`crate::batteries::chemistry::validate_operating_temp_range`], which
/// checks `min < max` — this checks each bound against a plausible envelope.
#[must_use]
pub fn operating_temp_absurd_range(input: &BatteryLintInput<'_>) -> Vec<LintFinding> {
    let mut out = Vec::new();
    if let Some(min) = input.operating_temp_min_c
        && min.is_finite()
        && min < OPERATING_TEMP_MIN_PLAUSIBLE_C
    {
        out.push(LintFinding {
            code: "battery.operating_temp_range_implausible",
            field: "operatingTempMinC",
            severity: LintSeverity::Notice,
            message: format!(
                "operatingTempMinC ({min}°C) is outside the plausible range for any known battery \
                 chemistry — intended?"
            ),
        });
    }
    if let Some(max) = input.operating_temp_max_c
        && max.is_finite()
        && max > OPERATING_TEMP_MAX_PLAUSIBLE_C
    {
        out.push(LintFinding {
            code: "battery.operating_temp_range_implausible",
            field: "operatingTempMaxC",
            severity: LintSeverity::Notice,
            message: format!(
                "operatingTempMaxC ({max}°C) is outside the plausible range for any known battery \
                 chemistry — intended?"
            ),
        });
    }
    out
}

/// Run every battery plausibility lint and collect the findings.
#[must_use]
pub fn lint_battery(input: &BatteryLintInput<'_>) -> Vec<LintFinding> {
    let mut out = Vec::new();
    out.extend(energy_capacity_mismatch(input));
    out.extend(rated_capacity_kwh_wh_mismatch(input));
    out.extend(remaining_capacity_fade_mismatch(input));
    out.extend(remaining_capacity_ah_mismatch(input));
    out.extend(material_composition_sums(input));
    out.extend(manufacturing_date_in_future(input));
    out.extend(operating_temp_absurd_range(input));
    out
}
