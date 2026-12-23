//! Construction products product group plugin — EU CPR 2024/3110.
//!
//! Validates the mandatory declaration fields and stores manufacturer-supplied
//! carbon footprint values. Compliance thresholds are pending the delegated act
//! CPR Art. 75(1) leaves to the Commission, and none is adopted, so the
//! determination is `NOT_ASSESSED`.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, PluginComplianceStatus,
    PluginContext, PluginError, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};
use serde_json::Value;

#[derive(Default)]
struct ConstructionPlugin;

impl DppProductGroupPlugin for ConstructionPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "construction",
            name: "Odal Node Construction Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU CPR 2024/3110 construction product validation",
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
            .require_str("productFamily")
            .require_country("countryOfOrigin")
            .require_non_negative("co2ePerFunctionalUnitKg")
            .require_str("functionalUnit")
            .optional_pct("recycledContentPct")
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerFunctionalUnitKg"))
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledContentPct"),
            ))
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

export_plugin!(ConstructionPlugin);

#[cfg(test)]
mod tests;
