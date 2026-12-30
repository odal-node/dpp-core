//! An example plugin: furniture, with a rule of your own.
//!
//! It shows what every plugin does: say who it is, refuse data that is wrong, and say what
//! it makes of the rest.
//!
//! The rule is invented. It is what a company might ask of its own furniture, and no law
//! asks for it. So it gives a warning and never a violation: a violation says that a law
//! which governs the product is broken.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_RECYCLED_CONTENT_PCT, PluginComplianceStatus, PluginContext,
    PluginError, PluginFinding, PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};

#[cfg(test)]
mod tests;

/// The recycled content this company asks of its furniture, in percent.
const OWN_MINIMUM_PCT: f64 = 30.0;

/// The values the furniture schema lists. A plugin that takes another one is content with
/// data that no passport can hold.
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
struct ExampleFurniture;

impl DppProductGroupPlugin for ExampleFurniture {
    /// Who the plugin is. A host runs it for this product group and for no other.
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "furniture",
            name: "Example furniture plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "Furniture data, and the recycled content the maker asks for",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    /// The versions of the furniture schema whose data the plugin takes. A host sends no
    /// data in any other.
    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.3.0".into(),
            max_version: "1.3.0".into(),
        }
    }

    /// Refuse data that is wrong. The validator collects every failure, so that one answer
    /// names them all.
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

    /// Say what to make of data that is right.
    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let recycled = num(input, "recycledContentPct");
        // No law is judged here, so the status says so, whatever our own rule finds.
        let result = PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_RECYCLED_CONTENT_PCT, recycled);
        let (code, message) = match recycled {
            Some(pct) if pct >= OWN_MINIMUM_PCT => return Ok(result),
            Some(pct) => (
                "example.recycled_content.low",
                format!("The recycled content is {pct} %. We ask for {OWN_MINIMUM_PCT} % or more."),
            ),
            // A figure that is not stated is not known. It is not zero.
            None => (
                "example.recycled_content.missing",
                format!(
                    "The recycled content is not stated. We ask for {OWN_MINIMUM_PCT} % or more."
                ),
            ),
        };
        Ok(result.with_warning(PluginFinding::new(code, "/recycledContentPct", message)))
    }
}

export_plugin!(ExampleFurniture);
