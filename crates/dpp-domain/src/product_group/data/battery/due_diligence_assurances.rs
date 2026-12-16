//! [`DueDiligenceAssurances`] — the third-party assurances a battery's due diligence rests on.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::error::DueDiligenceAssurancesError;
use crate::document::DocumentReference;

/// The documents of the third-party assurances of recognised due diligence schemes, each
/// stated once.
///
/// One [`DocumentReference`] to each assurance, so the media type of the document travels
/// with its link. The list never holds a reference twice: the schema declares
/// `uniqueItems`, and this type refuses a repeat on construction and on read, so the two
/// agree on what a valid list is. Order is kept as given. A list that is empty states
/// nothing, and is refused by the schema's `minItems` and by this type alike.
///
/// Two references that differ in their title or media type are two references, as they are
/// to the schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<DocumentReference>", into = "Vec<DocumentReference>")]
pub struct DueDiligenceAssurances(Vec<DocumentReference>);

impl DueDiligenceAssurances {
    /// Build the list, refusing an empty one and a reference stated twice.
    ///
    /// # Errors
    ///
    /// [`DueDiligenceAssurancesError::Empty`] for no reference, and
    /// [`DueDiligenceAssurancesError::Repeated`], naming the position of the first
    /// reference that repeats an earlier one.
    pub fn new(documents: Vec<DocumentReference>) -> Result<Self, DueDiligenceAssurancesError> {
        if documents.is_empty() {
            return Err(DueDiligenceAssurancesError::Empty);
        }
        // One pass: `insert` is false for a reference already seen, so the first repeat
        // is found in order and its position is the one named.
        let mut seen = HashSet::with_capacity(documents.len());
        for (at, document) in documents.iter().enumerate() {
            if !seen.insert(document) {
                return Err(DueDiligenceAssurancesError::Repeated { at });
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

impl TryFrom<Vec<DocumentReference>> for DueDiligenceAssurances {
    type Error = DueDiligenceAssurancesError;

    fn try_from(documents: Vec<DocumentReference>) -> Result<Self, Self::Error> {
        Self::new(documents)
    }
}

impl From<DueDiligenceAssurances> for Vec<DocumentReference> {
    fn from(assurances: DueDiligenceAssurances) -> Self {
        assurances.0
    }
}
