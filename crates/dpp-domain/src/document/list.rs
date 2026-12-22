//! [`DocumentList`] — the references of one data point that links several documents.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{DocumentListError, DocumentReference};

/// A list of references to the documents of one data point, each stated once.
///
/// Version 4 of the Commission's guidance asks for a "web link(s) to the document(s)" for the
/// spare parts, the dismantling information, the safety measures and the test reports, so a data
/// point may be several documents. A battery's due diligence assurances are a list of the same
/// kind, one document for each third-party assurance. One [`DocumentReference`] to each, so the
/// media type and the integrity of a document travel with its link. The list never holds a
/// reference twice: the
/// schema declares `uniqueItems`, and this type refuses a repeat on construction and on read, so
/// the two agree on what a valid list is. Order is kept as given. A list that is empty states
/// nothing, and is refused by the schema's `minItems` and by this type alike.
///
/// Two references that differ in their title, media type or integrity are two references, as they
/// are to the schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<DocumentReference>", into = "Vec<DocumentReference>")]
pub struct DocumentList(Vec<DocumentReference>);

impl DocumentList {
    /// Build the list, refusing an empty one and a reference stated twice.
    ///
    /// # Errors
    ///
    /// [`DocumentListError::Empty`] for no reference, and [`DocumentListError::Repeated`], naming
    /// the position of the first reference that repeats an earlier one.
    pub fn new(documents: Vec<DocumentReference>) -> Result<Self, DocumentListError> {
        if documents.is_empty() {
            return Err(DocumentListError::Empty);
        }
        // One pass: `insert` is false for a reference already seen, so the first repeat is found
        // in order and its position is the one named.
        let mut seen = HashSet::with_capacity(documents.len());
        for (at, document) in documents.iter().enumerate() {
            if !seen.insert(document) {
                return Err(DocumentListError::Repeated { at });
            }
        }
        Ok(Self(documents))
    }

    /// The references, in the order they were given.
    #[must_use]
    pub fn as_slice(&self) -> &[DocumentReference] {
        &self.0
    }
}

impl TryFrom<Vec<DocumentReference>> for DocumentList {
    type Error = DocumentListError;

    fn try_from(documents: Vec<DocumentReference>) -> Result<Self, Self::Error> {
        Self::new(documents)
    }
}

impl From<DocumentList> for Vec<DocumentReference> {
    fn from(list: DocumentList) -> Self {
        list.0
    }
}
