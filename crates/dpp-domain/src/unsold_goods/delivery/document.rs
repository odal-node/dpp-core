//! [`CitedDocument`] — a figure, with the document it came from.

use super::figure::DeliveryFigure;

/// One citation of a delivery or reception document, with the figure it states.
///
/// A year's records cite documents, and several records can cite the same one. A
/// caller lists a document once for every record that cites it, or once in all; the
/// comparison counts it once either way, by [`Self::id`].
///
/// # How a document is identified
///
/// By an identifier the caller chooses. The evidence model holds the kind of a
/// document and nothing that identifies one ([`EvidenceKind`](crate::unsold_goods::EvidenceKind)),
/// and the crate reads no file, so it has no content hash to use. A host that keeps
/// the files should use the hash of the file's bytes: two uploads of one scan are
/// then one document, which a name or a database row would not say. Two identifiers
/// that differ in any character are two documents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitedDocument {
    /// The caller's identifier for the document, such as the hash of its content.
    pub id: String,
    /// What the document states.
    pub figure: DeliveryFigure,
}
