//! The contract's interface file, its name and its version.

/// The contract between a plugin and its host, in the interface language of the
/// WebAssembly component model.
///
/// A host generates its bindings from this text, and so does `dpp-plugin-sdk`.
/// Most generators read a file, so a program keeps its own copy of
/// `wit/plugin.wit` and asserts in a test that it equals this constant.
pub const WIT: &str = include_str!("../../wit/plugin.wit");

/// The interface a plugin exports, without its version.
pub const CONTRACT_INTERFACE: &str = "odal:plugin/product-group";

/// The version of a contract, as the name of the exported interface states it.
///
/// The patch number is left out, because a patch may only correct the text of the
/// interface file and never what it declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractVersion {
    /// Moves when anything the contract declares changes. Every type is compared
    /// field by field when a plugin is loaded, so nothing smaller is compatible.
    pub major: u64,
    /// Moves when another interface is added beside the ones there are.
    pub minor: u64,
}

impl ContractVersion {
    /// The version this build of the crate describes.
    pub const CURRENT: Self = Self { major: 2, minor: 0 };

    /// Whether a host built against this crate can run a plugin built for `self`.
    ///
    /// The major version has to be the same, and the plugin's minor version no
    /// newer than the host's.
    #[must_use]
    #[expect(
        clippy::absurd_extreme_comparisons,
        reason = "the host's minor version is 0 until an interface is added"
    )]
    pub const fn is_supported(self) -> bool {
        self.major == Self::CURRENT.major && self.minor <= Self::CURRENT.minor
    }
}

impl std::fmt::Display for ContractVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}
