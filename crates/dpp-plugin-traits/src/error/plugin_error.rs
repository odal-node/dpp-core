//! The errors a plugin reports to its host.

use thiserror::Error;

/// Why one field was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginFieldError {
    /// JSON pointer to the failing field, e.g. `"/fibreComposition/0/pct"`.
    pub field: String,
    /// Error code for programmatic handling (e.g. `"out_of_range"`, `"missing"`).
    pub code: String,
    /// Human-readable error message.
    pub message: String,
}

impl std::fmt::Display for PluginFieldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} ({})", self.field, self.message, self.code)
    }
}

/// Each failure as `field: message (code)`, in the order the plugin reported them.
fn listed(errors: &[PluginFieldError]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// Why a call to a plugin failed.
///
/// Not `#[non_exhaustive]`: the contract fixes this list for as long as its major
/// version lasts, so a reader can handle every case and know that it has.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PluginError {
    /// The input could not be read at all.
    #[error("invalid input: {0}")]
    InvalidInput(String),
    /// The input was read, and these fields are wrong.
    #[error("validation errors: {}", listed(.0))]
    ValidationErrors(Vec<PluginFieldError>),
    /// The input is valid and the calculation still failed.
    #[error("calculation failed: {0}")]
    Calculation(String),
    /// The plugin does not accept data in this schema version.
    #[error("schema version not supported: {0}")]
    UnsupportedSchemaVersion(String),
    /// A fault of the plugin itself.
    #[error("internal plugin error: {0}")]
    Internal(String),
}
