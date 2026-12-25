//! The descriptor a plugin gives when it writes only its identity and its versions.

use super::super::*;
use crate::context::PluginContext;
use crate::descriptor::SchemaVersionRange;
use crate::error::PluginError;
use crate::result::PluginResult;

/// A plugin that states `homepage` and answers nothing else.
struct Stated(Option<&'static str>);

impl DppProductGroupPlugin for Stated {
    fn plugin_identity(&self) -> PluginIdentity {
        PluginIdentity {
            product_group: "textile",
            name: "Textile",
            version: "0.1.0",
            description: "Validates textile data",
            license: "Apache-2.0",
            author: "Example GmbH",
            homepage: self.0,
        }
    }

    fn schema_version_range(&self) -> SchemaVersionRange {
        SchemaVersionRange {
            min_version: "1.0.0".into(),
            max_version: "1.1.0".into(),
        }
    }

    fn validate_input(&self, _: &PluginInput, _: &PluginContext) -> Result<(), PluginError> {
        unreachable!("a descriptor asks for no assessment")
    }

    fn calculate_metrics(
        &self,
        _: &PluginInput,
        _: &PluginContext,
    ) -> Result<PluginResult, PluginError> {
        unreachable!("a descriptor asks for no assessment")
    }
}

/// Cargo writes an empty text where `Cargo.toml` states no homepage, and that is none.
#[test]
fn a_homepage_is_described_only_where_one_is_stated() {
    for (stated, described) in [
        (None, None),
        (Some(""), None),
        (Some("https://example.com"), Some("https://example.com")),
    ] {
        let descriptor = Stated(stated).descriptor();
        assert_eq!(descriptor.homepage.as_deref(), described);
        assert_eq!(descriptor.product_group, "textile");
        assert_eq!(descriptor.schemas, [Stated(stated).schema_version_range()]);
    }
}
