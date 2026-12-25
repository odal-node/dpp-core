//! Aluminium product group plugin — EU ESPR carbon intensity and recycled content.
//!
//! It checks the data and passes the declared figures on. No act sets a limit on the
//! carbon intensity of aluminium, by production route or otherwise, so the status is
//! always `NOT_ASSESSED`.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, PluginComplianceStatus,
    PluginContext, PluginError, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};
use serde_json::json;

#[derive(Default)]
struct AluminiumPlugin;

impl DppProductGroupPlugin for AluminiumPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "aluminium",
            name: "Odal Node Aluminium Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU ESPR aluminium carbon-intensity validation",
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
            .require_str("alloyGrade")
            .require_enum(
                "productionRoute",
                &["primary", "secondary-recycled", "mixed"],
            )
            .require_non_negative("co2ePerTonneKg")
            .require_pct("recycledContentPct")
            .require_country("countryOfOrigin")
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerTonneKg"))
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledContentPct"),
            )
            .with_extra(json!({ "productionRoute": input.get("productionRoute") })))
    }
}

export_plugin!(AluminiumPlugin);

#[cfg(test)]
mod tests;
