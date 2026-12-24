//! The index calculation itself.

use serde::{Deserialize, Serialize};

use super::parameters::{MAX_SCORE, MIN_SCORE, PriorityPartScores, RepairabilityIndexInputs};
use super::thresholds::RepairabilityIndexRuleset;
use crate::clock::AssessmentClock;
use crate::error::CalcError;
use crate::receipt::{CalculationReceipt, jcs_hash};

/// Repairability class shown on the energy label. Annex II, Table 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepairabilityClass {
    A,
    B,
    C,
    D,
    E,
}

/// Result of an index calculation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepairabilityIndexResult {
    /// The index R, on the regulation's 1,00–5,00 scale, as the formula gives it. It can
    /// have four decimals; the product information sheet shows two.
    pub index: f64,
    /// The class R falls into.
    pub class: RepairabilityClass,
    /// Aggregated SDD.
    pub disassembly_depth: f64,
    /// Aggregated SF.
    pub fasteners: f64,
    /// Aggregated ST.
    pub tools: f64,
    /// Whether the foldable weight set was applied.
    pub foldable: bool,
    /// Proof of calculation, naming the ruleset and its version.
    pub receipt: CalculationReceipt,
}

fn check_range(label: &str, score: u8) -> Result<(), CalcError> {
    if !(MIN_SCORE..=MAX_SCORE).contains(&score) {
        return Err(CalcError::InvalidInput(format!(
            "{label} must be {MIN_SCORE}–{MAX_SCORE} per Annex IV point 5, got {score}"
        )));
    }
    Ok(())
}

/// For the parameters Annex IV point 5 scores in three steps and not five.
fn check_three_steps(label: &str, score: u8) -> Result<(), CalcError> {
    if !matches!(score, 1 | 3 | 5) {
        return Err(CalcError::InvalidInput(format!(
            "{label} must be 1, 3 or 5 per Annex IV point 5, got {score}"
        )));
    }
    Ok(())
}

fn check_parts(
    label: &str,
    parts: &PriorityPartScores,
    check: fn(&str, u8) -> Result<(), CalcError>,
) -> Result<(), CalcError> {
    for (i, s) in parts.each().iter().enumerate() {
        check(&format!("{label} priority part {i}"), *s)?;
    }
    if let Some(fm) = parts.folding_mechanism {
        check(&format!("{label} folding mechanism"), fm)?;
    }
    Ok(())
}

/// A weight or a class boundary in hundredths, the unit the act states each one in.
///
/// The index is added up in whole numbers. Its value is often one a class begins at, and a
/// sum of binary fractions lands a hair below as easily as on it. A number with more
/// decimals would be another one when rounded, so it is refused.
fn hundredths(number: f64) -> Result<i64, CalcError> {
    let whole = (number * 100.0).round();
    if (number * 100.0 - whole).abs() < 1e-6 {
        Ok(whole as i64)
    } else {
        Err(CalcError::InvalidInput(format!(
            "a weight or class boundary of a repairability index ruleset has at most two \
             decimals, got {number}"
        )))
    }
}

/// Weighted aggregation of one part-level parameter, in hundredths.
fn aggregate(
    parts: &PriorityPartScores,
    ruleset: &dyn RepairabilityIndexRuleset,
) -> Result<i64, CalcError> {
    let w = ruleset.part_weights(parts.is_foldable());
    let weighted = |score: u8, weight: f64| Ok(i64::from(score) * hundredths(weight)?);
    let mut total = weighted(parts.battery, w.battery)?
        + weighted(parts.display_assembly, w.display_assembly)?
        + weighted(parts.back_cover, w.back_cover)?;

    // The six minor parts share one weight.
    for s in [
        parts.front_camera,
        parts.rear_camera,
        parts.charging_port,
        parts.mechanical_button,
        parts.microphone,
        parts.speaker,
    ] {
        total += weighted(s, w.minor_part)?;
    }

    if let (Some(score), Some(weight)) = (parts.folding_mechanism, w.folding_mechanism) {
        total += weighted(score, weight)?;
    }
    Ok(total)
}

/// Calculate the repairability index and class for a smartphone or slate tablet.
///
/// The class is that of the index itself. Annex IV point 5 gives the formula and no
/// rounding, and Annex II Table 4 sorts R: 3,996 is below 4,00 and so class B, although a
/// sheet with two decimals shows 4,00.
///
/// # Errors
/// [`CalcError::InvalidInput`] if any score is one Annex IV point 5 does not give: outside
/// 1–5, or 2 or 4 for a fastener, the software updates or the repair information. Also if
/// the ruleset has a weight or a class boundary with more than two decimals.
/// Whatever [`Effectivity::ensure_active_on`](crate::ruleset::Effectivity::ensure_active_on)
/// refuses, when the ruleset does not govern `clock.law_in_force_on`.
/// [`CalcError::CrossFieldViolation`] if the three part-level parameters
/// disagree about whether the product is foldable — foldability is a property of
/// the product and selects the weight set, so it cannot differ between SDD, SF
/// and ST.
pub fn calculate(
    inputs: &RepairabilityIndexInputs,
    ruleset: &dyn RepairabilityIndexRuleset,
    clock: AssessmentClock,
) -> Result<RepairabilityIndexResult, CalcError> {
    check_parts("disassembly depth", &inputs.disassembly_depth, check_range)?;
    check_parts("fasteners", &inputs.fasteners, check_three_steps)?;
    check_parts("tools", &inputs.tools, check_range)?;
    check_range("spare parts", inputs.spare_parts)?;
    check_three_steps("software updates", inputs.software_updates)?;
    check_three_steps("repair information", inputs.repair_information)?;
    ruleset
        .effectivity()
        .ensure_active_on(ruleset.id(), clock.law_in_force_on)?;

    let foldable = inputs.disassembly_depth.is_foldable();
    if inputs.fasteners.is_foldable() != foldable || inputs.tools.is_foldable() != foldable {
        return Err(CalcError::CrossFieldViolation(
            "foldability must agree across disassembly depth, fasteners and tools — \
             it is a product property that selects the Annex IV weight set"
                .into(),
        ));
    }

    let sdd = aggregate(&inputs.disassembly_depth, ruleset)?;
    let sf = aggregate(&inputs.fasteners, ruleset)?;
    let st = aggregate(&inputs.tools, ruleset)?;

    // In ten-thousandths: an aggregate in hundredths times a weight in hundredths.
    let w = ruleset.weights();
    let index = sdd * hundredths(w.disassembly_depth)?
        + sf * hundredths(w.fasteners)?
        + st * hundredths(w.tools)?
        + i64::from(inputs.spare_parts) * 100 * hundredths(w.spare_parts)?
        + i64::from(inputs.software_updates) * 100 * hundredths(w.software_updates)?
        + i64::from(inputs.repair_information) * 100 * hundredths(w.repair_information)?;

    let b = ruleset.class_boundaries();
    let reaches = |boundary: f64| Ok::<_, CalcError>(index >= hundredths(boundary)? * 100);
    let class = if reaches(b.a)? {
        RepairabilityClass::A
    } else if reaches(b.b)? {
        RepairabilityClass::B
    } else if reaches(b.c)? {
        RepairabilityClass::C
    } else if reaches(b.d)? {
        RepairabilityClass::D
    } else {
        RepairabilityClass::E
    };

    let index = index as f64 / 10_000.0;
    let [disassembly_depth, fasteners, tools] = [sdd, sf, st].map(|part| part as f64 / 100.0);
    let output_hash = jcs_hash(&(index, class, disassembly_depth, fasteners, tools, foldable))?;
    let receipt = CalculationReceipt::for_ruleset(inputs, ruleset, clock, output_hash)?;

    Ok(RepairabilityIndexResult {
        index,
        class,
        disassembly_depth,
        fasteners,
        tools,
        foldable,
        receipt,
    })
}
