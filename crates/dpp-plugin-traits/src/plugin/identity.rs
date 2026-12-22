//! The plugin trait and the identity a plugin answers with.

use crate::context::PluginContext;
use crate::descriptor::{PluginDescriptor, SchemaVersionRange};
use crate::error::PluginError;
use crate::result::PluginResult;

/// The product group data a plugin is given, parsed from JSON.
pub type PluginInput = serde_json::Value;

/// Who a plugin is and who stands behind it.
///
/// Every field is the author's own statement and none has a default. A default
/// licence, author or homepage would be a claim made in the name of whoever did
/// not write it.
pub struct PluginIdentity {
    /// ProductGroup key this plugin handles, e.g. `"textile"`, `"steel"`, `"battery"`.
    pub product_group: &'static str,
    /// Human-readable plugin name.
    pub name: &'static str,
    /// SemVer version string of the plugin itself, typically
    /// `env!("CARGO_PKG_VERSION")`.
    pub version: &'static str,
    /// Brief description of what this plugin does.
    pub description: &'static str,
    /// SPDX license identifier, typically `env!("CARGO_PKG_LICENSE")`.
    pub license: &'static str,
    /// Plugin author or organisation, typically `env!("CARGO_PKG_AUTHORS")`.
    pub author: &'static str,
    /// URL for plugin documentation or source code, if there is one.
    pub homepage: Option<&'static str>,
}

/// What a product group plugin implements.
///
/// `dpp-plugin-sdk` turns an implementation into a component that exports the
/// contract. Implementations must be deterministic: the same data and context give
/// the same answer. They have no way to do I/O.
pub trait DppProductGroupPlugin: Send + Sync {
    /// The fields that distinguish this plugin's identity (see [`PluginIdentity`]).
    fn plugin_identity(&self) -> PluginIdentity;

    /// The product group schema versions this plugin accepts.
    fn schema_version_range(&self) -> SchemaVersionRange;

    /// What this plugin says about itself, built from [`Self::plugin_identity`]
    /// and [`Self::schema_version_range`].
    fn descriptor(&self) -> PluginDescriptor {
        let id = self.plugin_identity();
        PluginDescriptor {
            product_group: id.product_group.to_owned(),
            name: id.name.to_owned(),
            version: id.version.to_owned(),
            description: id.description.to_owned(),
            license: id.license.to_owned(),
            author: id.author.to_owned(),
            homepage: id.homepage.map(str::to_owned),
            schemas: vec![self.schema_version_range()],
        }
    }

    /// Validate the structure and field constraints of the product group input.
    ///
    /// Returns `Ok(())` if the input is structurally valid, or a descriptive
    /// error if a required field is missing or out of range. Prefer
    /// `PluginError::ValidationErrors` with per-field detail over
    /// `PluginError::InvalidInput` for better error reporting.
    fn validate_input(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<(), PluginError>;

    /// Compute compliance metrics from the product group input.
    ///
    /// `dpp-plugin-sdk` calls [`Self::validate_input`] before this, so a host never
    /// receives an assessment of data that is refused there.
    ///
    /// Leave out a metric that does not apply to this product group.
    fn calculate_metrics(
        &self,
        input: &PluginInput,
        context: &PluginContext,
    ) -> Result<PluginResult, PluginError>;

    /// Generate a passport-ready product group data JSON payload.
    ///
    /// Applies any normalisation or enrichment required by the product group schema
    /// (e.g. rounding, unit conversion). The output is stored verbatim in the DPP.
    /// Takes `input` by value — a pass-through implementation returns it
    /// directly instead of cloning.
    fn generate_passport(
        &self,
        input: PluginInput,
        context: &PluginContext,
    ) -> Result<serde_json::Value, PluginError>;
}
