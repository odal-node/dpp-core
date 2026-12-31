//! The rules between a battery's fields that its JSON schema cannot state.

use super::super::common::cross_field::{link_error, link_or_text_error};
use dpp_rules::batteries::chemistry::listed_chemistry;
use dpp_rules::batteries::critical_raw_material::critical_raw_material;

use super::{BatteryChemistries, BatteryChemistry, BatteryData};
use crate::field_error::FieldError;

/// Validate a battery's operating temperature range (`min < max` when both are
/// declared). Delegates to [`dpp_rules`].
pub fn validate_battery_operating_temp(
    min_c: Option<f64>,
    max_c: Option<f64>,
) -> Result<(), String> {
    dpp_rules::batteries::chemistry::validate_operating_temp_range(min_c, max_c)
}

/// Metals declared with recycled content `> 0` that the battery's chemistries do
/// not contain (a data-integrity contradiction, e.g. cobalt on LFP). Delegates
/// to [`dpp_rules`]. `chemistries` are as written: codes such as `"lithiumIonLFP"`,
/// or the earlier words such as `"LFP"`.
pub fn battery_recycled_chemistry_conflicts(
    chemistries: &[&str],
    cobalt_pct: Option<f64>,
    lithium_pct: Option<f64>,
    nickel_pct: Option<f64>,
    lead_pct: Option<f64>,
) -> Vec<&'static str> {
    dpp_rules::batteries::recycled_content::recycled_content_chemistry_conflicts(
        chemistries,
        cobalt_pct,
        lithium_pct,
        nickel_pct,
        lead_pct,
    )
}

/// Whether a passport from before v3.0.0 states one of the codes as its text.
///
/// Those versions had words and no codes, so to them it was free text, whose metals nobody knows.
/// It stays that: a passport they accepted is published, and has to stay valid to change its status.
fn is_a_code_in_an_earlier_text(stated: &BatteryChemistries) -> bool {
    let Some(text) = stated.earlier_text().map(str::trim) else {
        return false;
    };
    listed_chemistry(text).is_some_and(|listed| listed.code.eq_ignore_ascii_case(text))
}

/// What is wrong with the chemistries as they are written.
///
/// The text of a passport from before v3.0.0 has to name one: the schema asked for one character,
/// and a space is one. In a list, a chemistry on the Commission's list is stated by its code and
/// by nothing else, so that everyone who looks for the code finds it.
///
/// This is asked of an author and not on a read. A code the Commission adds later could name an
/// entry of a passport that is already signed, and that passport has to stay readable.
fn chemistry_errors(battery: &BatteryData) -> Vec<FieldError> {
    let stated = &battery.battery_chemistry;
    if let Some(text) = stated.earlier_text() {
        if text.trim().is_empty() {
            return vec![FieldError {
                field: "/batteryChemistry".to_owned(),
                message: "the chemistry must be named".to_owned(),
            }];
        }
        return Vec::new();
    }
    stated
        .as_slice()
        .iter()
        .enumerate()
        .filter_map(|(at, chemistry)| {
            let BatteryChemistry::Other(text) = chemistry else {
                return None;
            };
            let code = listed_chemistry(text)?.code;
            Some(FieldError {
                field: format!("/batteryChemistry/{at}"),
                message: format!(
                    "'{text}' is on the Commission's battery-chemistry list, so it is stated by \
                     its code: write '{code}'"
                ),
            })
        })
        .collect()
}

/// The critical raw materials that are not stated by their code.
///
/// The list is a closed one in law, so there is no other text to take: a name that is not on it is
/// refused. Data from before v3.0.0, which the form of the chemistry tells, had the names as free
/// text and is not asked.
///
/// Like the chemistries, this is asked of an author and not on a read.
fn critical_raw_material_errors(battery: &BatteryData) -> Vec<FieldError> {
    if battery.battery_chemistry.earlier_text().is_some() {
        return Vec::new();
    }
    let materials = battery.critical_raw_materials.iter().flatten();
    materials
        .enumerate()
        .filter_map(|(at, material)| {
            let name = &material.name;
            let message = match critical_raw_material(name) {
                Some(listed) if listed.code == name => return None,
                Some(listed) => format!(
                    "'{name}' is stated by its code on the Commission's critical-raw-material \
                     list: write '{}'",
                    listed.code
                ),
                None => format!(
                    "'{name}' is not on the Commission's critical-raw-material list, which holds \
                     the materials of Annex II to Regulation (EU) 2024/1252"
                ),
            };
            Some(FieldError {
                field: format!("/criticalRawMaterials/{at}/name"),
                message,
            })
        })
        .collect()
}

pub(super) fn cross_field_errors(battery: &BatteryData) -> Vec<FieldError> {
    let mut errors = chemistry_errors(battery);
    errors.extend(critical_raw_material_errors(battery));
    // Operating temperature range must be physically coherent (min < max).
    if let Err(message) =
        validate_battery_operating_temp(battery.operating_temp_min_c, battery.operating_temp_max_c)
    {
        errors.push(FieldError {
            field: "/operatingTempMinC".to_owned(),
            message,
        });
    }
    // Recycled content declared for a metal the chemistry does not contain
    // is a data-integrity contradiction (e.g. cobalt on LFP).
    let chemistries = battery.battery_chemistry.as_written();
    let conflicts = if is_a_code_in_an_earlier_text(&battery.battery_chemistry) {
        Vec::new()
    } else {
        battery_recycled_chemistry_conflicts(
            &chemistries,
            battery.recycled_content_cobalt_pct,
            battery.recycled_content_lithium_pct,
            battery.recycled_content_nickel_pct,
            battery.recycled_content_lead_pct,
        )
    };
    for metal in conflicts {
        let field = match metal {
            "cobalt" => "/recycledContentCobaltPct",
            "lithium" => "/recycledContentLithiumPct",
            "nickel" => "/recycledContentNickelPct",
            "lead" => "/recycledContentLeadPct",
            _ => "/recycledContent",
        };
        errors.push(FieldError {
            field: field.to_owned(),
            message: format!(
                "{metal} recycled content declared for a {} battery, \
                 which contains no {metal}",
                chemistries.join(" and ")
            ),
        });
    }
    errors.extend(link_error(
        "dueDiligenceUrl",
        battery.due_diligence_url.as_deref(),
    ));
    errors.extend(link_or_text_error(
        "disassemblyInstructionsUrl",
        battery.disassembly_instructions_url.as_deref(),
    ));
    errors
}
