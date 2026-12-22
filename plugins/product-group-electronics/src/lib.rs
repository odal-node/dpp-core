//! Electronics product group plugin — EU Reg. 2023/1670 + 2023/1669.
//!
//! Compliance rules:
//! - Energy class E/F/G → NON_COMPLIANT (fails minimum ecodesign requirement).
//! - Repairability score < 4.0 → NON_COMPLIANT (below EU minimum).
//! - Repairability ≥ 6.0 AND energy class A/B/C → COMPLIANT.
//! - Otherwise (borderline) → NOT_ASSESSED.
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
use dpp_plugin_sdk::validate::{Validator, num, str_of};
use serde_json::Value;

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
            // Optional, but when present it gates the verdict (pass ≥ 6.0), so it
            // must be a real 0–10 score, not an unbounded value.
            .optional_range("repairabilityScore", 0.0, 10.0)
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        let co2e = num(input, "co2ePerUnitKg");
        let repair = num(input, "repairabilityScore");
        let recycled = num(input, "recycledContentPct");
        let energy_class = str_of(input, "energyEfficiencyClass");

        let energy_fail = matches!(energy_class, Some("E") | Some("F") | Some("G"));
        let energy_pass = matches!(energy_class, Some("A") | Some("B") | Some("C"));
        let repair_fail = repair.is_some_and(|s| s < 4.0);
        let repair_pass = repair.is_some_and(|s| s >= 6.0);

        let status = if energy_fail || repair_fail {
            PluginComplianceStatus::NonCompliant
        } else if energy_pass && repair_pass {
            PluginComplianceStatus::Compliant
        } else {
            PluginComplianceStatus::NotAssessed
        };

        Ok(PluginResult::new(status)
            .maybe_metric(METRIC_CO2E_SCORE, co2e)
            .maybe_metric(METRIC_REPAIRABILITY_INDEX, repair)
            .maybe_metric(METRIC_RECYCLED_CONTENT_PCT, recycled))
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

export_plugin!(ElectronicsPlugin);

#[cfg(test)]
mod tests;
