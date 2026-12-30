//! Example: one compiled plugin on the data of one product, and what it answers.
//!
//! Run with: `just try-plugin <plugin.wasm> <data.json> [YYYY-MM-DD]`. The plugin can be
//! yours, from any folder. The data is JSON that names its `productGroup`, and the date is
//! the day the product was placed on the market.
//!
//! It ends in an error where a host would not run the plugin, or where the plugin refuses
//! the data.

// An example shows its result, so it prints.
#![allow(clippy::print_stdout)]

use std::path::Path;

use dpp_domain::ProductGroupCatalog;
use plugin_conformance::Plugin;
use plugin_conformance::bindings::exports::odal::plugin::product_group::{
    ComplianceStatus, Context, PluginError,
};
use serde_json::Value;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).filter(|arg| !arg.is_empty());
    let (Some(file), Some(data)) = (args.next(), args.next()) else {
        return Err("usage: just try-plugin <plugin.wasm> <data.json> [YYYY-MM-DD]".into());
    };
    let placed = args.next();

    // A host picks the plugin by the group, and does not send the group with the data.
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(data)?)?;
    let group = data
        .as_object_mut()
        .and_then(|members| members.remove("productGroup"))
        .and_then(|group| group.as_str().map(str::to_owned))
        .ok_or("the data does not name its `productGroup`")?;
    let catalog = ProductGroupCatalog::new();
    let known = catalog.get(&group);

    let plugin = Plugin::load(Path::new(&file), &group).map_err(|refusal| refusal.to_string())?;
    let who = &plugin.descriptor;
    println!("{} {} by {}", who.name, who.version, who.author);

    let context = Context {
        law_in_force_on: placed,
        schema_version: known.map(|group| group.current_schema_version.clone()),
    };
    let (answer, _) = plugin.assess(&data.to_string(), &context)?;
    let assessment = match answer {
        Ok(assessment) => assessment,
        Err(PluginError::ValidationErrors(errors)) => {
            for error in &errors {
                println!("  wrong      {}: {}", error.field, error.message);
            }
            return Err(format!("the plugin refuses the data for {} fields", errors.len()).into());
        }
        Err(other) => return Err(format!("{other:?}").into()),
    };
    let status = match assessment.status {
        ComplianceStatus::Compliant => "compliant",
        ComplianceStatus::NonCompliant => "non-compliant",
        ComplianceStatus::NotAssessed => "not assessed",
        ComplianceStatus::PassthroughNoValidation => "passed through",
        ComplianceStatus::NotImplemented => "not implemented",
    };
    println!("  status     {status}");
    for metric in &assessment.metrics {
        println!("  metric     {} = {}", metric.name, metric.value);
    }
    for finding in &assessment.violations {
        println!("  violation  {}: {}", finding.field, finding.message);
    }
    for finding in &assessment.warnings {
        println!("  warning    {}: {}", finding.field, finding.message);
    }
    Ok(())
}
