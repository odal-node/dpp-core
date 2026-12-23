//! Furniture product group plugin — EU ESPR Working Plan 2025–2030.
//!
//! Validates mandatory declaration fields and stores manufacturer-supplied
//! environmental data. Compliance thresholds are pending a delegated act (the
//! Working Plan's indicative adoption year is 2028; none is adopted), so the
//! determination is `NOT_ASSESSED`.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT,
    METRIC_REPAIRABILITY_INDEX, PluginComplianceStatus, PluginContext, PluginError, PluginIdentity,
    PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};

/// The values the furniture schema lists.
const PRODUCT_TYPES: &[&str] = &["chair", "table", "sofa", "shelf", "bed", "other"];
const PRIMARY_MATERIALS: &[&str] = &[
    "solid-wood",
    "engineered-wood",
    "metal",
    "upholstered",
    "mixed",
    "other",
];

#[derive(Default)]
struct FurniturePlugin;

impl DppProductGroupPlugin for FurniturePlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "furniture",
            name: "Odal Node Furniture Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU ESPR furniture validation and metrics",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.3.0".into(),
            max_version: "1.3.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        _context: &PluginContext,
    ) -> Result<(), PluginError> {
        Validator::new(input)
            .require_product_identifier("productIdentifier")
            .require_enum("productType", PRODUCT_TYPES)
            .require_enum("primaryMaterial", PRIMARY_MATERIALS)
            .require_country("countryOfOrigin")
            .optional_pct("recycledContentPct")
            .optional_non_negative("co2ePerUnitKg")
            .optional_range("repairabilityScore", 0.0, 10.0)
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerUnitKg"))
            .maybe_metric(METRIC_REPAIRABILITY_INDEX, num(input, "repairabilityScore"))
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledContentPct"),
            ))
    }
}

export_plugin!(FurniturePlugin);

#[cfg(test)]
mod tests;
