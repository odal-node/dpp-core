//! One checked version of a `did:webvh` DID.

use chrono::{DateTime, Utc};
use serde_json::Value;

/// The document a log entry published, and when its maker says that was.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct DidWebvhVersion {
    /// The number of the entry and its hash, `1-Qm…`. It names this version, and every
    /// entry before it, beyond doubt.
    pub version_id: String,
    /// When the entry was made, as its maker states. Nobody else vouches for it.
    pub version_time: DateTime<Utc>,
    /// The DID document. Its `id` is the DID as it was then, and a later entry can have
    /// another address.
    pub document: Value,
}

impl DidWebvhVersion {
    /// The DID of this version. The log is only accepted when every document has one.
    #[must_use]
    pub fn did(&self) -> &str {
        self.document["id"].as_str().unwrap_or_default()
    }
}
