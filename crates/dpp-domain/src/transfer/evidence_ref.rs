//! [`TransferEvidenceRef`] — a typed reference to a supporting document.

use serde::{Deserialize, Serialize};

/// A supporting document reference bound to a transfer record.
///
/// The document type is an identifier chosen by the caller, and the digest is
/// the lowercase hexadecimal SHA-256 of the document's bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferEvidenceRef {
    /// What the document is, as an identifier the caller chooses.
    pub document_type: String,
    /// The lowercase hexadecimal SHA-256 of the document's bytes.
    pub sha256: String,
}
