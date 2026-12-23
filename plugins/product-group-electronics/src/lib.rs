//! Electronics product group plugin — EU Reg. 2023/1670 + 2023/1669.
//!
//! It checks the data and passes the declared figures on. The status is always
//! `NOT_ASSESSED`, because nothing in the data settles compliance by itself:
//!
//! - The energy efficiency class is a class on a label (Regulation (EU) 2023/1669,
//!   Annex II). No class is too low to be sold, and Regulation (EU) 2023/1670, which
//!   sets the ecodesign requirements, names none.
//! - `repairabilityScore` is a heuristic from 0 to 10. It is not the repairability
//!   index of Regulation (EU) 2023/1669, which runs from 1 to 5 and sets a class and
//!   no minimum.
//!
//! "electronics" is the **product group**; `productCategory` (one of the four
//! device types Regulation (EU) 2023/1670 Art. 1(1) enumerates) is a product
//! category the plugin records but does not dispatch on.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, METRIC_CO2E_SCORE, METRIC_RECYCLED_CONTENT_PCT,
    METRIC_REPAIRABILITY_INDEX, PluginComplianceStatus, PluginContext, PluginError, PluginIdentity,
    PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::{Validator, num};

#[derive(Default)]
struct ElectronicsPlugin;

impl DppProductGroupPlugin for ElectronicsPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "electronics",
            name: "Odal Node Electronics Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU Electronics DPP energy/repairability validation",
            license: env!("CARGO_PKG_LICENSE"),
            author: env!("CARGO_PKG_AUTHORS"),
            homepage: Some(env!("CARGO_PKG_HOMEPAGE")),
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.4.0".into(),
            max_version: "1.6.0".into(),
        }
    }

    fn validate_input(
        &self,
        input: &PluginInput,
        _context: &PluginContext,
    ) -> Result<(), PluginError> {
        Validator::new(input)
            .require_product_identifier("productIdentifier")
            .require_enum(
                "productCategory",
                &[
                    "smartphone",
                    "other-mobile-phone",
                    "cordless-phone",
                    "tablet",
                ],
            )
            .require_enum(
                "energyEfficiencyClass",
                &["A", "B", "C", "D", "E", "F", "G"],
            )
            .require_non_negative("co2ePerUnitKg")
            .optional_pct("recycledContentPct")
            // An object since schema v1.1.0: the score, and the criteria behind it.
            .optional_object_range("repairabilityScore", "overall", 0.0, 10.0)
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let repairability = input
            .get("repairabilityScore")
            .and_then(|score| num(score, "overall"));
        Ok(PluginResult::new(PluginComplianceStatus::NotAssessed)
            .maybe_metric(METRIC_CO2E_SCORE, num(input, "co2ePerUnitKg"))
            .maybe_metric(METRIC_REPAIRABILITY_INDEX, repairability)
            .maybe_metric(
                METRIC_RECYCLED_CONTENT_PCT,
                num(input, "recycledContentPct"),
            ))
    }
}

export_plugin!(ElectronicsPlugin);

#[cfg(test)]
mod tests;
