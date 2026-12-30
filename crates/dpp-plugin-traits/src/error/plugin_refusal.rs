//! The reasons a host does not run a plugin, or not on this data.

use thiserror::Error;

use crate::contract::ContractVersion;
use crate::descriptor::SchemaVersionRange;

/// Why a host does not run a plugin, or not on the data it holds.
///
/// Each reason is its own variant, because each has its own remedy. A host treats
/// all of them alike in one respect: the plugin does not run.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PluginRefusal {
    /// The plugin asks its host for something. It may ask for nothing.
    #[error("the plugin imports {}, and a plugin may import nothing", .0.join(", "))]
    Imports(Vec<String>),
    /// The component does not export the plugin contract, so it is not a plugin.
    #[error("the component does not export the product group plugin contract")]
    NoContract,
    /// The exported contract states no version that can be read.
    #[error("the contract version in `{0}` is not a semantic version")]
    UnreadableVersion(String),
    /// The plugin was built for another version of the contract.
    #[error("the plugin was built for contract {plugin}, and this host speaks {host}")]
    UnsupportedContract {
        /// The version the plugin states.
        plugin: String,
        /// The version the host speaks.
        host: ContractVersion,
    },
    /// The component exports the contract more than once in the host's major version,
    /// so nothing says which export a runtime would call.
    #[error("the component exports the contract more than once: {}", .0.join(", "))]
    AmbiguousContract(Vec<String>),
    /// The plugin serves another product group than the one it was loaded for.
    #[error("the plugin serves `{served}`, not `{wanted}`")]
    ProductGroup {
        /// The product group the host wanted it for.
        wanted: String,
        /// The product group the plugin says it serves.
        served: String,
    },
    /// The plugin does not accept data in this schema version.
    #[error("the plugin accepts schema versions {}, not {requested}", ranges(.accepted))]
    SchemaVersion {
        /// The version the data is written in.
        requested: String,
        /// The versions the plugin accepts.
        accepted: Vec<SchemaVersionRange>,
    },
}

fn ranges(accepted: &[SchemaVersionRange]) -> String {
    if accepted.is_empty() {
        return "none".to_owned();
    }
    accepted
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}
