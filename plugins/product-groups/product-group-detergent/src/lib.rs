//! Detergent & surfactant product group plugin — EU Regulation 2026/405.
//!
//! Art. 4(1) requires surfactants to be biodegradable, from 23 September 2029. A
//! surfactant declared not to be gets a warning and no verdict: Art. 4(2) exempts active
//! substances used as disinfectants, and the data does not say whether one is. The
//! status is therefore always `NOT_ASSESSED`.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, PluginComplianceStatus, PluginContext, PluginError,
    PluginFinding, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};
use serde_json::Value;

/// The values the detergent schema lists.
const PRODUCT_TYPES: &[&str] = &[
    "laundry",
    "dishwashing",
    "surface-cleaner",
    "personal-care",
    "other",
];
const FORMATS: &[&str] = &["liquid", "powder", "tablet", "gel", "concentrate", "other"];

#[derive(Default)]
struct DetergentPlugin;

impl DppProductGroupPlugin for DetergentPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "detergent",
            name: "Odal Node Detergent Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU 2026/405 detergent biodegradability validation",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.2.0".into(),
            max_version: "1.2.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        _context: &PluginContext,
    ) -> Result<(), PluginError> {
        let mut data = Validator::new(input);
        data.require_product_identifier("productIdentifier")
            .require_enum("productType", PRODUCT_TYPES)
            .require_enum("format", FORMATS)
            .require_non_empty_array("surfactants")
            .require_country("countryOfOrigin")
            .optional_non_negative("co2ePerUnitKg");

        // Each surfactant must declare biodegradability as a boolean. The one
        // check of this product group is only meaningful if the field is
        // actually present — an omitted, null, or non-boolean value must be
        // rejected, not silently pass without a warning.
        if let Some(arr) = input.get("surfactants").and_then(Value::as_array) {
            for (i, s) in arr.iter().enumerate() {
                let declared = s.get("biodegradable").filter(|v| !v.is_null());
                if declared.and_then(Value::as_bool).is_none() {
                    let code = if declared.is_some() {
                        "type"
                    } else {
                        "missing"
                    };
                    data.refuse(
                        format!("/surfactants/{i}/biodegradable"),
                        code,
                        "each surfactant must declare biodegradable as a boolean",
                    );
                }
            }
        }
        data.finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let result = PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerUnitKg"));
        Ok(input
            .get("surfactants")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, s)| s.get("biodegradable").and_then(Value::as_bool) == Some(false))
            .fold(result, |result, (i, _)| {
                result.with_warning(PluginFinding::new(
                    "detergent.surfactants.not_biodegradable",
                    format!("/surfactants/{i}/biodegradable"),
                    "The surfactant is declared not biodegradable. Regulation (EU) 2026/405 \
                     Art. 4(1) requires surfactants to be, from 23 September 2029, unless they \
                     are active substances used as disinfectants and meet a condition of Art. 4(2).",
                ))
            }))
    }
}

export_plugin!(DetergentPlugin);

#[cfg(test)]
mod tests;
