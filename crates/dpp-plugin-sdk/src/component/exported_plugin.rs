//! The contract, answered from a plugin author's implementation.

use std::marker::PhantomData;

use dpp_plugin_traits::{DppProductGroupPlugin, PluginContext, PluginError, PluginInput};
use dpp_rules::common::date::CalendarDate;

use super::bindings::exports::odal::plugin::product_group as wire;

/// Answers the contract with the plugin `P`.
///
/// [`export_plugin!`](crate::export_plugin) names this type; a plugin has no other
/// use for it.
pub struct ExportedPlugin<P>(PhantomData<P>);

/// Read what the host sent for `plugin`, or say why the plugin cannot take it.
fn read<P: DppProductGroupPlugin>(
    plugin: &P,
    data: &str,
    context: wire::Context,
) -> Result<(PluginInput, PluginContext), PluginError> {
    let input = serde_json::from_str(data).map_err(|e| PluginError::InvalidInput(e.to_string()))?;
    let context = PluginContext::from(context);
    // An unreadable date must not pass for an unknown one: a plugin would then ask
    // for a date the host believes it has given.
    if let Some(date) = &context.law_in_force_on
        && CalendarDate::parse_iso(date).is_none()
    {
        return Err(PluginError::InvalidInput(format!(
            "the context's law-in-force-on '{date}' is not a date written YYYY-MM-DD"
        )));
    }
    // A host asks before it dispatches. This is for one that did not.
    if let Some(version) = &context.schema_version {
        plugin
            .descriptor()
            .check_schema_version(version)
            .map_err(|refusal| PluginError::UnsupportedSchemaVersion(refusal.to_string()))?;
    }
    Ok((input, context))
}

impl<P: DppProductGroupPlugin + Default> wire::Guest for ExportedPlugin<P> {
    fn describe() -> wire::Descriptor {
        P::default().descriptor().into()
    }

    fn validate(data: String, context: wire::Context) -> Result<(), wire::PluginError> {
        let plugin = P::default();
        let (input, context) = read(&plugin, &data, context)?;
        Ok(plugin.validate_input(&input, &context)?)
    }

    fn calculate_metrics(
        data: String,
        context: wire::Context,
    ) -> Result<wire::Assessment, wire::PluginError> {
        let plugin = P::default();
        let (input, context) = read(&plugin, &data, context)?;
        // The contract promises that data `validate` refuses is refused here too, and
        // does not leave that to each author.
        plugin.validate_input(&input, &context)?;
        let result = plugin.calculate_metrics(&input, &context)?;
        Ok(result.try_into()?)
    }

    fn generate_passport(
        data: String,
        context: wire::Context,
    ) -> Result<String, wire::PluginError> {
        let plugin = P::default();
        let (input, context) = read(&plugin, &data, context)?;
        Ok(plugin.generate_passport(input, &context)?.to_string())
    }
}
