//! What a plugin says about itself ([`PluginDescriptor`]), and the schema versions
//! it accepts ([`SchemaVersionRange`]).

mod plugin_descriptor;
mod schema_version_range;
#[cfg(test)]
mod tests;

pub use plugin_descriptor::*;
pub use schema_version_range::*;
