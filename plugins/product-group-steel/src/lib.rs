//! Iron & Steel product group plugin — EU ESPR carbon intensity and recycled content.
//!
//! It checks the data and passes the declared figures on. No act sets a limit on the
//! carbon intensity of steel, by production route or otherwise, so the status is always
//! `NOT_ASSESSED`. The intensities per route in `dpp-rules` are typical values and not
//! limits.
//!
//! "steel" is the **product group**; the steel form (`flat`/`long`/`tube`, carried as
//! `productCategory`) is a product category the plugin records but does not dispatch on.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT, PluginComplianceStatus,
    PluginContext, PluginError, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};
use serde_json::json;

#[derive(Default)]
struct SteelPlugin;

impl DppProductGroupPlugin for SteelPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "steel",
            name: "Odal Node Steel Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU ESPR steel carbon-intensity validation and metrics",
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
            .require_non_negative("co2ePerTonneSteel")
            .require_pct("recycledScrapContentPct")
            .require_str("productCategory")
            .require_enum(
                "productionRoute",
                &["blast-furnace", "electric-arc", "direct-reduction"],
            )
            .require_country("countryOfOrigin")
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        // The data states tonnes of CO₂e per tonne of steel, and the metric is in kg.
        let co2e_kg = num(input, "co2ePerTonneSteel").map(|tonnes| tonnes * 1000.0);
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, co2e_kg)
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledScrapContentPct"),
            )
            .with_extra(json!({ "productionRoute": input.get("productionRoute") })))
    }
}

export_plugin!(SteelPlugin);

#[cfg(test)]
mod tests;
