//! Detergent & surfactant product group plugin — EU Regulation 2026/405.
//!
//! Hard check available today: all surfactants must be readily biodegradable.
//! Any surfactant declaring `biodegradable: false` makes the product
//! `NON_COMPLIANT`. Full DPP thresholds (mandate 2029) are pending.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, PluginComplianceStatus, PluginContext, PluginError,
    PluginFieldError, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};
use serde_json::Value;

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
        Validator::new(input)
            .require_product_identifier("productIdentifier")
            .require_str("productType")
            .require_str("format")
            .require_non_empty_array("surfactants")
            .require_country("countryOfOrigin")
            .optional_non_negative("co2ePerUnitKg")
            .finish()?;

        // Each surfactant must declare biodegradability as a boolean. The
        // product group's one hard check ("all surfactants readily biodegradable") is
        // only meaningful if the field is actually present — an omitted, null,
        // or non-boolean value must be rejected, not silently pass as
        // NotAssessed.
        let mut errors = Vec::new();
        if let Some(arr) = input.get("surfactants").and_then(Value::as_array) {
            for (i, s) in arr.iter().enumerate() {
                let declared = s.get("biodegradable").filter(|v| !v.is_null());
                if declared.and_then(Value::as_bool).is_none() {
                    let code = if declared.is_some() {
                        "type"
                    } else {
                        "missing"
                    };
                    errors.push(PluginFieldError {
                        field: format!("/surfactants/{i}/biodegradable"),
                        code: code.into(),
                        message: "each surfactant must declare biodegradable as a boolean".into(),
                    });
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(PluginError::ValidationErrors(errors))
        }
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let has_non_biodegradable = input
            .get("surfactants")
            .and_then(Value::as_array)
            .is_some_and(|arr| {
                arr.iter()
                    .any(|s| s.get("biodegradable").and_then(Value::as_bool) == Some(false))
            });
        let status = if has_non_biodegradable {
            PluginComplianceStatus::NonCompliant
        } else {
            PluginComplianceStatus::NotAssessed
        };
        Ok(PluginResult::new(status).maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerUnitKg")))
    }

    fn generate_passport(
        &self,
        input: PluginInput,
        context: &PluginContext,
    ) -> Result<Value, PluginError> {
        self.validate_input(&input, context)?;
        Ok(input)
    }
}

export_plugin!(DetergentPlugin);

#[cfg(test)]
mod tests;
