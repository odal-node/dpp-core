//! Battery product group plugin — EU Battery Regulation 2023/1542.
//!
//! Reference implementation of the [`DppProductGroupPlugin`] contract on top of
//! `dpp-plugin-sdk`. The crate contains only the plugin's domain logic;
//! [`export_plugin!`] makes it a component that exports the contract.
//!
//! ## ProductGroup vs. product category
//!
//! "battery" is a **product group** — the EU delegated-act bucket the host dispatches
//! on. It is distinct from a *product category* (e.g. `"portable"`,
//! `"industrial"`, `"ev"`), which the Battery Regulation carries as the
//! `batteryType` data field. The product group selects this plugin; the product
//! category is an attribute this plugin may branch on internally. The two are
//! never interchangeable as dispatch keys.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::rules::batteries::battery_facts::BatteryFacts;
use dpp_plugin_sdk::rules::batteries::battery_use::{BatteryUse, SIGNS_OF_USE};
use dpp_plugin_sdk::rules::batteries::category::BATTERY_TYPES;
use dpp_plugin_sdk::rules::batteries::chemistry::{is_chemistry_code, listed_chemistry};
use dpp_plugin_sdk::rules::batteries::degradation::{
    Annex7ParameterSet, annex_vii_parameter_set_for,
};
use dpp_plugin_sdk::rules::batteries::due_diligence::{DueDiligenceSecondLife, OperatorScope};
use dpp_plugin_sdk::rules::batteries::passport_content::{
    EMPTY_SAYS_NONE, MissingFact, NEVER_FALSE, fields_not_applicable, mandatory_alternatives,
    mandatory_fields, not_yet_available_alternatives, not_yet_available_fields,
    undetermined_fields,
};
use dpp_plugin_sdk::rules::batteries::passport_scope::shown_to_owe_no_passport;
use dpp_plugin_sdk::rules::common::date::CalendarDate;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, PluginComplianceStatus, PluginContext, PluginError,
    PluginFieldError, PluginFinding, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num, str_of};
use serde_json::{Value, json};
use std::collections::BTreeSet;

mod recycled_content;

#[derive(Default)]
struct BatteryPlugin;

impl DppProductGroupPlugin for BatteryPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "battery",
            name: "Odal Node Battery Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU Battery Regulation 2023/1542 structural validation and metrics",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    // From v2.7.0, the first version that carries `productIdentifier`, which
    // `validate_input` requires. An older document is brought up to the current
    // version before it gets here.
    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "2.7.0".into(),
            max_version: "3.0.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<(), PluginError> {
        let mut validator = Validator::new(input);
        let list = input.get("batteryChemistry").and_then(Value::as_array);
        if states_a_list_of_chemistries(context).unwrap_or(list.is_some()) {
            validator.require_non_empty_array("batteryChemistry");
            refuse_wrong_chemistries(list.map_or(&[], Vec::as_slice), &mut validator);
        } else {
            validator.require_str("batteryChemistry");
        }
        validator
            .require_product_identifier("productIdentifier")
            // 🚨 The category is not one field among several: it selects which
            // obligations apply at all. Art. 8(2) does not reach LMT batteries,
            // and the Art. 8(4) second-life carve-out turns on status, so a
            // determination computed without it is computed against the wrong
            // instrument. The schema has always required it; this tier did not,
            // which let the plugin declare itself satisfied with input its own
            // calculation then reads as `unwrap_or("")`.
            .require_enum("batteryType", &BATTERY_TYPES)
            .require_positive("nominalVoltageV")
            .require_positive("nominalCapacityAh")
            // Optional from schema v2.8.0, where the guidance defers the carbon
            // footprint the figure would be read as.
            .optional_non_negative("co2ePerUnitKg")
            .optional_positive_int("expectedLifetimeCycles")
            .optional_pct("recycledContentCobaltPct")
            .optional_pct("recycledContentLithiumPct")
            .optional_pct("recycledContentNickelPct")
            .optional_pct("recycledContentLeadPct")
            .optional_pct("stateOfHealthPct")
            .optional_pct("initialRoundTripEfficiencyPct")
            .optional_pct("roundTripEfficiencyAtHalfCycleLifePct")
            .optional_pct("renewableContentPct")
            .optional_pct("capacityThresholdForExhaustionPct")
            .finish()?;
        one_placing_date(input, context)
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        // Metrics are only meaningful for structurally valid input.
        self.validate_input(input, context)?;

        let co2e = num(input, "co2ePerUnitKg");

        // The Battery Regulation tracks recycled content *per metal* (cobalt,
        // lithium, nickel, lead), so the flat `recycled_content_pct` metric is
        // left unset and the full per-metal breakdown travels under `extra`.
        //
        // This used to report the mean of the declared metals there. Art. 8(2)
        // and 8(3) set a separate minimum per metal, over two different
        // measurement bases — for cobalt, lithium and nickel the share is
        // measured in *active materials*, for lead it is the share *present in
        // the battery*. A mean conflates four thresholds and two denominators
        // into one figure the regulation never asks for, and a reader takes it
        // for a compliance number. Nothing downstream can undo that, because by
        // then the four inputs are gone.
        let declared = recycled_content::declared_shares(input);

        let chemistries: Vec<&str> = match input.get("batteryChemistry") {
            Some(Value::Array(entries)) => entries.iter().filter_map(Value::as_str).collect(),
            // A code in an earlier version's text is free text, so its metals are not known.
            Some(Value::String(text)) if !is_chemistry_code(text) => vec![text],
            _ => Vec::new(),
        };
        let battery_type = input
            .get("batteryType")
            .and_then(Value::as_str)
            .unwrap_or("");

        let mut warnings: Vec<PluginFinding> = Vec::new();

        warnings.extend(annex_xiii_content_findings(input, context, battery_type));
        warnings.extend(annex_vii_state_of_health_finding(
            input,
            context,
            battery_type,
        ));
        let recycled = recycled_content::recycled_content_findings(
            input,
            placed_on_market(input, context),
            battery_type,
            &chemistries,
            declared,
        );
        warnings.extend(recycled.warnings);

        // Plausibility: rated energy (kWh) vs nominal V×Ah. A gross mismatch
        // (outside [0.5×, 2×]) is almost always a unit-entry error (e.g. Wh
        // typed as kWh). Advisory only — never blocks.
        if let (Some(v), Some(ah), Some(kwh)) = (
            num(input, "nominalVoltageV"),
            num(input, "nominalCapacityAh"),
            num(input, "ratedCapacityKwh"),
        ) {
            let nominal_kwh = v * ah / 1000.0;
            if kwh > 0.0 && nominal_kwh > 0.0 {
                let ratio = kwh / nominal_kwh;
                if !(0.5..=2.0).contains(&ratio) {
                    warnings.push(PluginFinding::new(
                        "battery.rated_capacity.inconsistent_with_nominal",
                        "/ratedCapacityKwh",
                        format!(
                            "Rated capacity {kwh:.2} kWh is inconsistent with nominal \
                             {v}V × {ah}Ah = {nominal_kwh:.2} kWh — check units.",
                        ),
                    ));
                }
            }
        }

        // A minimum that binds this battery and is not met settles it. Without one
        // the status is NotAssessed and never Compliant: the CO2e thresholds, for
        // one, wait for delegated acts under Art. 7(2), so co2e is passed through
        // as a metric.
        let status = if recycled.violations.is_empty() {
            PluginComplianceStatus::NotAssessed
        } else {
            PluginComplianceStatus::NonCompliant
        };
        let result = PluginResult::new(status)
            .maybe_metric(METRIC_CO2E_SCORE, co2e)
            .with_extra(json!({
                "recycledContentByMetal": {
                    "cobaltPct": declared.cobalt_pct,
                    "lithiumPct": declared.lithium_pct,
                    "nickelPct": declared.nickel_pct,
                    "leadPct": declared.lead_pct,
                },
                "carbonFootprintClass": input.get("carbonFootprintClass"),
                "batteryType": input.get("batteryType"),
            }));
        let result = recycled
            .violations
            .into_iter()
            .fold(result, PluginResult::with_violation);
        Ok(warnings
            .into_iter()
            .fold(result, PluginResult::with_warning))
    }
}

/// Whether the data is in a schema version that states its chemistries as a list, which v3.0.0 is
/// the first to do. `None` when the host does not say which version it is.
fn states_a_list_of_chemistries(context: &PluginContext) -> Option<bool> {
    let (major, _) = context.schema_version.as_deref()?.split_once('.')?;
    Some(major.parse::<u64>().ok()? >= 3)
}

/// Refuse an entry of the list of chemistries that is no text, one that is blank, one that is
/// stated twice and one that names a listed chemistry by anything but its code. The schema refuses
/// the first three too, and the domain the last.
fn refuse_wrong_chemistries(stated: &[Value], validator: &mut Validator<'_>) {
    let mut seen = BTreeSet::new();
    for (at, entry) in stated.iter().enumerate() {
        let (code, message) = match entry.as_str() {
            None => ("type", "a chemistry must be a text".to_owned()),
            Some(text) if text.trim().is_empty() => {
                ("empty", "a chemistry must be named".to_owned())
            }
            Some(text) if !seen.insert(text) => {
                ("duplicate", "a chemistry is stated once".to_owned())
            }
            Some(text) => match listed_chemistry(text) {
                Some(listed) if listed.code != text => (
                    "out_of_range",
                    format!(
                        "'{text}' is on the Commission's battery-chemistry list, so it is stated \
                         by its code: write '{}'",
                        listed.code
                    ),
                ),
                _ => continue,
            },
        };
        validator.refuse(format!("/batteryChemistry/{at}"), code, message);
    }
}

/// Annex XIII content the battery's category owes, and content it must not
/// carry — the Commission's per-category data-point table, read at create time.
///
/// The binding check is the host's, at first publish. Repeating it here is not
/// duplication of the *rule* — the table has one home in `dpp-rules` and both
/// callers read it — but of the *moment*: a passport that will be refused at
/// publish should not have to reach publish to discover why, and a field the
/// guidance says must not be filled is never mentioned there at all.
///
/// Missing content is reported as **one** finding rather than one per field.
/// An EV battery owes more than 50 mandatory fields and a fresh draft carries almost
/// none, so per-field advisories would put dozens of findings into a document
/// that is stored, signed and served. The publish refusal names them
/// individually, which is where per-field precision is worth its size.
///
/// A battery that owes no passport produces nothing here, and [`shown_to_owe_no_passport`] says
/// which those are. The host publishes it without asking for this content.
///
/// A new battery leaves its state of health and its use without a value, and one finding names
/// what is not yet available. It announces no refusal.
///
/// A field whose obligation turns on a fact the payload does not state (`dueDiligenceUrl`, on
/// the placing date and the Art. 47 declaration, and the state of health and the use, on the
/// status) gets one finding per missing fact, because the host refuses the publish for the same
/// reason. The placing date may stand on the passport instead, and the host then
/// gives it in the context. A host that gives none may not have a passport yet, so
/// the finding says the publish is refused only if the passport does not state the
/// date either.
fn annex_xiii_content_findings(
    input: &PluginInput,
    context: &PluginContext,
    battery_type: &str,
) -> Vec<PluginFinding> {
    let mut out = Vec::new();
    let facts = content_facts(input, context);
    if shown_to_owe_no_passport(
        battery_type,
        num(input, "ratedCapacityKwh"),
        facts.placed_on_market,
    ) {
        return out;
    }

    // A dotted name is a member of an object, absent when the object or the
    // member is. Text that is only whitespace states nothing, so it is absent too,
    // and so is a text keyed by language (`{"en-IE": "..."}`) with no entry or
    // with only blank texts: an object states nothing when every member is blank. So
    // is an empty list, but for the two that say "none" with one.
    let blank = |v: &Value| v.as_str().is_some_and(|t| t.trim().is_empty());
    let states_nothing = |path: &str, v: &Value| {
        v.is_null()
            || blank(v)
            || (v.as_array().is_some_and(Vec::is_empty) && !EMPTY_SAYS_NONE.contains(&path))
    };
    let absent = |path: &str| {
        path.split('.')
            .try_fold(input, |at, key| at.get(key))
            .is_none_or(|v| {
                states_nothing(path, v) || v.as_object().is_some_and(|map| map.values().all(blank))
            })
    };
    let mut waiting: Vec<(MissingFact, Vec<&str>)> = Vec::new();
    for (field, fact) in undetermined_fields(battery_type, facts) {
        match waiting.iter_mut().find(|(f, _)| *f == fact) {
            Some((_, fields)) => fields.push(field),
            None => waiting.push((fact, vec![field])),
        }
    }
    // A fact that is asked for below, with what waits on it, is not listed here as well.
    let asked_for = |field: &str| waiting.iter().any(|(fact, _)| fact.field() == field);
    let mut missing: Vec<String> = mandatory_fields(battery_type, facts)
        .filter(|f| absent(f) && !asked_for(f))
        .map(str::to_owned)
        .collect();
    // A point several fields can meet is met by any one of them: it is missing only when
    // none is stated, and is then reported as the group.
    let one_of = |group: &[&str]| format!("one of {}", group.join(" / "));
    missing.extend(
        mandatory_alternatives(battery_type, facts)
            .filter(|group| group.iter().all(|f| absent(f)))
            .map(one_of),
    );
    if !missing.is_empty() {
        out.push(PluginFinding::new(
            "battery.annex_xiii.mandatory_content_incomplete",
            "/",
            format!(
                "{} field(s) the Commission's data-point guidance makes mandatory for a \
                 '{battery_type}' battery are absent or blank, and publishing will be refused until \
                 they are supplied: {}",
                missing.len(),
                missing.join(", ")
            ),
        ));
    }

    let awaited: Vec<String> = not_yet_available_fields(battery_type, facts)
        .filter(|f| absent(f))
        .map(str::to_owned)
        .chain(
            not_yet_available_alternatives(battery_type, facts)
                .filter(|group| group.iter().all(|f| absent(f)))
                .map(one_of),
        )
        .collect();
    if !awaited.is_empty() {
        out.push(PluginFinding::new(
            "battery.annex_xiii.not_yet_available",
            "/",
            format!(
                "not yet available, because the battery is new: {}. The Commission's data-point \
                 guidance lets a new battery leave them without a value, and they are owed once it \
                 is used",
                awaited.join(", ")
            ),
        ));
    }

    // The other half of the table, which nothing checked before: a field the
    // guidance marks "not to be filled/displayed" is not merely surplus. A
    // mandatory-fields check can never notice one, because it is looking for
    // absence.
    //
    // It is a top-level key or a member of one, and a key with no value states nothing, as at
    // publish.
    let keys: Vec<String> = input
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(key, value)| {
            let members = value.as_object().into_iter().flatten();
            let members = members.map(move |(name, value)| (format!("{key}.{name}"), value));
            std::iter::once((key.clone(), value)).chain(members)
        })
        .filter(|(key, value)| !states_nothing(key, value))
        .map(|(key, _)| key)
        .collect();
    let present: Vec<&str> = keys.iter().map(String::as_str).collect();
    for field in fields_not_applicable(&present, battery_type, facts) {
        out.push(PluginFinding::new(
            format!("battery.annex_xiii.{field}_not_applicable"),
            format!("/{}", field.replace('.', "/")),
            format!(
                "'{field}' is declared, but the Commission's data-point guidance marks it \
                 'not to be filled/displayed' for a '{battery_type}' battery — for several \
                 fields because the implementing act that will specify their format has not \
                 been adopted, so a value filed today cannot be the one it will ask for."
            ),
        ));
    }

    for field in NEVER_FALSE {
        if input.get(*field) == Some(&Value::Bool(false)) {
            out.push(PluginFinding::new(
                format!("battery.annex_xiii.{field}_false"),
                format!("/{field}"),
                format!(
                    "'{field}' is false, which says that a requirement of Regulation (EU) \
                     2023/1542 is not met. No battery is exempt from it, so publishing will be \
                     refused."
                ),
            ));
        }
    }

    for (fact, fields) in waiting {
        let source = fact.field();
        let consequence = match fact {
            MissingFact::PlacingDate => {
                "publishing will be refused unless the passport itself states the date, and this \
                 check was given none"
            }
            MissingFact::OperatorScope | MissingFact::Status => {
                "publishing will be refused until it is stated"
            }
        };
        out.push(PluginFinding::new(
            format!("battery.annex_xiii.{source}_missing"),
            format!("/{source}"),
            format!(
                "'{source}' is absent, and whether a '{battery_type}' battery owes {} turns on \
                 it, so {consequence}.",
                fields.join(", ")
            ),
        ));
    }

    out
}

/// The day this battery was placed on the market: as the host gives it, or else as
/// the battery's own data states it.
///
/// It decides which law governs the battery. [`one_placing_date`] has refused two
/// that differ, so the order they are read in decides nothing.
fn placed_on_market(input: &PluginInput, context: &PluginContext) -> Option<CalendarDate> {
    let read = |text: Option<&str>| text.and_then(CalendarDate::parse_iso);
    read(context.law_in_force_on.as_deref()).or_else(|| read(str_of(input, "placedOnMarketDate")))
}

/// Refuse a battery whose data and whose passport give two different placing dates,
/// as the domain type does.
fn one_placing_date(input: &PluginInput, context: &PluginContext) -> Result<(), PluginError> {
    let (Some(stated), Some(given)) = (
        str_of(input, "placedOnMarketDate"),
        context.law_in_force_on.as_deref(),
    ) else {
        return Ok(());
    };
    if CalendarDate::parse_iso(stated).is_none() || stated == given {
        return Ok(());
    }
    Err(PluginError::ValidationErrors(vec![PluginFieldError {
        field: "/placedOnMarketDate".into(),
        code: "conflict".into(),
        message: format!(
            "placedOnMarketDate is {stated} and the passport says {given}; the date decides \
             which law governs the battery, so it cannot have two values"
        ),
    }]))
}

/// The facts the content table's scheduled rows read, off the payload and the context.
///
/// Each is read strictly, and anything unreadable is absent rather than
/// guessed: a malformed date is no date, and an unrecognised declaration is no
/// declaration. The second-life limb reads `batteryStatus` as
/// [`recycled_content`]'s Art. 8(4) reader does, because Art. 47's second
/// paragraph sets the same condition: a repurposed, re-used or remanufactured
/// battery was on the market before that operation.
fn content_facts(input: &PluginInput, context: &PluginContext) -> BatteryFacts {
    let text = |key: &str| input.get(key).and_then(Value::as_str);
    let second_life = match text("batteryStatus") {
        Some("repurposed" | "reused" | "re-used" | "remanufactured") => {
            DueDiligenceSecondLife::PlacedBeforeOperations
        }
        _ => DueDiligenceSecondLife::None,
    };
    let placed_on_market = placed_on_market(input, context);
    let status = text("batteryStatus");
    let used = status.is_some_and(|status| status != "original")
        || SIGNS_OF_USE.iter().any(|path| {
            let path: Vec<&str> = path.split('.').collect();
            states_something(input, &path)
        })
        || put_into_service_on_another_day(input, placed_on_market);
    BatteryFacts {
        placed_on_market,
        second_life,
        operator_scope: text("dueDiligenceOperatorScope").and_then(OperatorScope::from_wire),
        battery_use: BatteryUse::shown(status.is_some(), used),
    }
}

/// Whether `path` leads to a count above zero, or to a text. A list on the way is searched whole.
fn states_something(at: &Value, path: &[&str]) -> bool {
    match (at, path) {
        (Value::Array(items), _) => items.iter().any(|item| states_something(item, path)),
        (_, [key, rest @ ..]) => at
            .get(key)
            .is_some_and(|member| states_something(member, rest)),
        (Value::Object(members), []) => members.values().any(|value| states_something(value, &[])),
        (Value::Number(count), []) => count.as_f64().is_some_and(|count| count > 0.0),
        (Value::String(text), []) => !text.trim().is_empty(),
        _ => false,
    }
}

/// Whether the battery was put into service on a day that is not its placing date.
fn put_into_service_on_another_day(input: &PluginInput, placed: Option<CalendarDate>) -> bool {
    let service = input
        .get("expectedLifetime")
        .and_then(|lifetime| lifetime.get("putIntoServiceDate"))
        .and_then(Value::as_str)
        .and_then(CalendarDate::parse_iso);
    service.is_some_and(|service| placed.is_some_and(|placed| placed != service))
}

/// Whether the declared state-of-health block is the one Annex VII Part A asks
/// of this battery's category.
///
/// The two lists are disjoint and the asymmetry is easy to get backwards: an
/// electric-vehicle battery reports state of certified energy and nothing else,
/// while stationary storage and LMT batteries report a five-parameter list.
/// Declaring the wrong one is not a missing field — it is the wrong parameter
/// set, which a completeness check cannot see. A first publish refuses it, where the battery owes a
/// passport.
fn annex_vii_state_of_health_finding(
    input: &PluginInput,
    context: &PluginContext,
    battery_type: &str,
) -> Option<PluginFinding> {
    let declared = input.get("stateOfHealth")?.get("parameterSet")?.as_str()?;
    let expected = match annex_vii_parameter_set_for(battery_type)? {
        Annex7ParameterSet::ElectricVehicle => "electricVehicle",
        Annex7ParameterSet::StationaryOrLmt => "stationaryOrLmt",
    };
    if declared == expected {
        return None;
    }
    let owes_no_passport = shown_to_owe_no_passport(
        battery_type,
        num(input, "ratedCapacityKwh"),
        placed_on_market(input, context),
    );
    let consequence = if owes_no_passport {
        ""
    } else {
        " Publishing will be refused until that list is stated or, for a new battery, none."
    };
    Some(PluginFinding::new(
        "battery.annex_vii.wrong_state_of_health_parameter_set",
        "/stateOfHealth/parameterSet",
        format!(
            "state of health is declared as '{declared}', but Annex VII Part A asks a \
             '{battery_type}' battery for '{expected}'.{consequence}"
        ),
    ))
}

export_plugin!(BatteryPlugin);

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
