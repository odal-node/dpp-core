//! Toy product group plugin — Regulation (EU) 2025/2509 on the safety of toys.
//!
//! The one check the data allows is the CE marking. Art. 17 requires it on every toy
//! made available, without exception, and the Regulation applies from 1 August 2030
//! (Art. 59). A toy without it that was placed on the market from that day on is
//! `NON_COMPLIANT`. With an earlier date or none the determination is `NOT_ASSESSED`,
//! with a warning. A toy that has the marking is `NOT_ASSESSED` too, since the marking
//! alone does not show that the toy is safe.

use dpp_plugin_sdk::export_plugin;
use dpp_plugin_sdk::rules::common::date::CalendarDate;
use dpp_plugin_sdk::traits::{
    DppProductGroupPlugin, PluginComplianceStatus, PluginContext, PluginError, PluginFinding,
    PluginIdentity, PluginInput, PluginResult, SchemaVersionRange,
};
use dpp_plugin_sdk::validate::Validator;
use serde_json::Value;

/// The day Regulation (EU) 2025/2509 starts to apply (Art. 59).
const APPLIES_FROM: CalendarDate = CalendarDate::new(2030, 8, 1);

/// The values the toy schema lists.
const AGE_GROUPS: &[&str] = &["0-3", "3-6", "6-12", "12+"];
const PRIMARY_MATERIALS: &[&str] = &["plastic", "wood", "metal", "textile", "mixed", "other"];

#[derive(Default)]
struct ToyPlugin;

impl DppProductGroupPlugin for ToyPlugin {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "toy",
            name: "Odal Node Toy Plugin",
            version: env!("CARGO_PKG_VERSION"),
            description: "EU 2025/2509 toy safety and CE-marking validation",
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
            .require_enum("ageGroup", AGE_GROUPS)
            .require_enum("primaryMaterial", PRIMARY_MATERIALS)
            .require_bool("ceMarking")
            .require_country("countryOfOrigin")
            .finish()
    }

    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        self.validate_input(input, context)?;
        if input.get("ceMarking").and_then(Value::as_bool) != Some(false) {
            return Ok(PluginResult::new(PluginComplianceStatus::NotAssessed));
        }
        let finding = |message: &str| {
            PluginFinding::new("toy.ce_marking.missing", "/ceMarking", message.to_owned())
        };
        let placed = context
            .law_in_force_on
            .as_deref()
            .and_then(CalendarDate::parse_iso);
        Ok(if placed.is_some_and(|day| day >= APPLIES_FROM) {
            PluginResult::new(PluginComplianceStatus::NonCompliant).with_violation(finding(
                "The toy is declared without the CE marking, which Regulation (EU) 2025/2509 \
                 Art. 17 requires on every toy made available on the market.",
            ))
        } else {
            PluginResult::new(PluginComplianceStatus::NotAssessed).with_warning(finding(
                "The toy is declared without the CE marking. Regulation (EU) 2025/2509 Art. 17 \
                 requires it of toys placed on the market from 1 August 2030. This toy was placed \
                 earlier, or its date is not known, so it is not judged here.",
            ))
        })
    }
}

export_plugin!(ToyPlugin);

#[cfg(test)]
mod tests;
