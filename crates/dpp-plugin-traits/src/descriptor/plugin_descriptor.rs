//! What a plugin says about itself.

use crate::descriptor::SchemaVersionRange;
use crate::error::PluginRefusal;

/// What a plugin says about itself.
///
/// It is the plugin's own statement. That it is true, and who wrote the plugin, is
/// for the host to establish by other means, such as a signature over the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginDescriptor {
    /// The product group the plugin serves, e.g. `"textile"`, `"steel"`, `"battery"`.
    pub product_group: String,
    /// Human-readable plugin name.
    pub name: String,
    /// SemVer version string of the plugin itself.
    pub version: String,
    /// Brief description of what this plugin does.
    pub description: String,
    /// SPDX license identifier.
    pub license: String,
    /// Plugin author or organisation.
    pub author: String,
    /// URL for plugin documentation or source code.
    pub homepage: Option<String>,
    /// The versions of the product group's schema this plugin accepts.
    pub schemas: Vec<SchemaVersionRange>,
}

impl PluginDescriptor {
    /// Check that the plugin serves the product group a host loads it for.
    ///
    /// # Errors
    ///
    /// [`PluginRefusal::ProductGroup`] when it serves another. A file under the
    /// wrong name would otherwise judge one kind of product by the rules of
    /// another.
    pub fn check_product_group(&self, wanted: &str) -> Result<(), PluginRefusal> {
        if self.product_group == wanted {
            return Ok(());
        }
        Err(PluginRefusal::ProductGroup {
            wanted: wanted.to_owned(),
            served: self.product_group.clone(),
        })
    }

    /// Check that the plugin accepts data in schema version `requested`.
    ///
    /// # Errors
    ///
    /// [`PluginRefusal::SchemaVersion`] when no range holds the version. A plugin
    /// that declares no range accepts nothing.
    pub fn check_schema_version(&self, requested: &str) -> Result<(), PluginRefusal> {
        if self.schemas.iter().any(|range| range.contains(requested)) {
            return Ok(());
        }
        Err(PluginRefusal::SchemaVersion {
            requested: requested.to_owned(),
            accepted: self.schemas.clone(),
        })
    }
}
