//! The plugin trait and the identity a plugin answers with.

use crate::error::PluginError;
use crate::meta::{PluginCapabilities, PluginCapability, PluginMeta};
use crate::result::PluginResult;
use crate::version::{AbiVersion, SchemaVersionRange};

/// Raw JSON input passed from the host to a plugin entry point.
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

/// The entry points every product group plugin must export.
///
/// The Wasm host calls these after deserialising JSON product group data from the
/// passport payload. Implementations must be deterministic and free of I/O.
pub trait DppProductGroupPlugin: Send + Sync {
    /// The fields that distinguish this plugin's identity (see [`PluginIdentity`]).
    fn plugin_identity(&self) -> PluginIdentity;

    /// The product group schema version range this plugin supports.
    fn schema_version_range(&self) -> SchemaVersionRange;

    /// Returns static metadata about this plugin.
    ///
    /// Built from [`Self::plugin_identity`].
    fn meta(&self) -> PluginMeta {
        let id = self.plugin_identity();
        PluginMeta {
            product_group: id.product_group.to_owned(),
            name: id.name.to_owned(),
            version: id.version.to_owned(),
            license: id.license.to_owned(),
            description: Some(id.description.to_owned()),
            author: id.author.to_owned(),
            homepage: id.homepage.map(str::to_owned),
        }
    }

    /// Returns the plugin's capability declaration for version negotiation.
    ///
    /// Built from [`Self::schema_version_range`] plus the standard
    /// `Validate`/`ComputeMetrics`/`GeneratePassport` capability set every
    /// plugin declares today. Override directly if a plugin needs a
    /// different capability set or negotiation limits.
    fn capabilities(&self) -> PluginCapabilities {
        PluginCapabilities {
            abi_version: AbiVersion::current(),
            supported_schemas: vec![self.schema_version_range()],
            capabilities: vec![
                PluginCapability::Validate,
                PluginCapability::ComputeMetrics,
                PluginCapability::GeneratePassport,
            ],
            min_host_version: None,
            max_fuel: None,
            max_memory_bytes: None,
        }
    }

    /// Validate the structure and field constraints of the product group input.
    ///
    /// Returns `Ok(())` if the input is structurally valid, or a descriptive
    /// error if a required field is missing or out of range. Prefer
    /// `PluginError::ValidationErrors` with per-field detail over
    /// `PluginError::InvalidInput` for better error reporting.
    fn validate_input(&self, input: &PluginInput) -> Result<(), PluginError>;

    /// Compute compliance metrics from the product group input.
    ///
    /// May return `None` for fields that do not apply to this product group.
    fn calculate_metrics(&self, input: &PluginInput) -> Result<PluginResult, PluginError>;

    /// Generate a passport-ready product group data JSON payload.
    ///
    /// Applies any normalisation or enrichment required by the product group schema
    /// (e.g. rounding, unit conversion). The output is stored verbatim in the DPP.
    /// Takes `input` by value — a pass-through implementation returns it
    /// directly instead of cloning.
    fn generate_passport(&self, input: PluginInput) -> Result<serde_json::Value, PluginError>;
}
