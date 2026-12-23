//! Textile product group plugin.
//!
//! It checks the data, the fibre composition included, and passes the declared figures
//! on. The delegated act for textiles is not adopted, so the status is always
//! `NOT_ASSESSED`. Fibres that add up to 100 % are data that can be true, and not a
//! textile that complies.

mod fibre_composition;

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT,
    METRIC_REPAIRABILITY_INDEX, PluginComplianceStatus, PluginContext, PluginError, PluginIdentity,
    PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};

#[derive(Default)]
struct TextilePlugin;

impl DppProductGroupPlugin for TextilePlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "textile",
            name: "Odal Node Textile Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU textile DPP fibre composition",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    // Declares the textile schema range.
    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.3.0".into(),
            max_version: "1.4.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        _context: &PluginContext,
    ) -> Result<(), PluginError> {
        Validator::new(input)
            // 🚨 Textile never asked for a bare `gtin`, so when every other
            // plugin's `require_gtin` had to be replaced by this call, this
            // one had nothing to replace. It came through the identifier
            // migration clean by accident — and the same accident left it
            // the only plugin checking no identifier at all.
            .require_product_identifier("productIdentifier")
            .require_non_empty_array("fibreComposition")
            .require_country("countryOfOrigin")
            .require_str("careInstructions")
            .require_str("chemicalComplianceStandard")
            .optional_pct("recycledContentPct")
            .optional_non_negative("carbonFootprintKgCo2e")
            .optional_range("repairScore", 0.0, 10.0)
            .finish()?;
        fibre_composition::check(input)
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "carbonFootprintKgCo2e"))
            .maybe_metric(METRIC_REPAIRABILITY_INDEX, num(input, "repairScore"))
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledContentPct"),
            ))
    }
}

export_plugin!(TextilePlugin);

#[cfg(test)]
mod tests;
