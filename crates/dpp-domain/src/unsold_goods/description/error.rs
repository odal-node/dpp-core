//! [`LineDescriptionError`] — why a list of descriptions was refused.

use thiserror::Error;

use crate::identifier::CnCategoryError;

/// Why a list of descriptions is refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum LineDescriptionError {
    /// An entry names no category, so it describes no line.
    #[error("the line description at position {index} names no CN category")]
    NoCategory {
        /// Position of the entry in the list.
        index: usize,
    },
    /// An entry names a category that is not one, so it would match no line.
    #[error("the line description at position {index}: {reason}")]
    Category {
        /// Position of the entry in the list.
        index: usize,
        /// What is wrong with the category.
        reason: CnCategoryError,
    },
    /// An entry names the same categories as an earlier one. Which wording is meant
    /// is the discloser's to say.
    #[error(
        "the line description at position {index} names the same CN categories as an earlier one"
    )]
    Duplicate {
        /// Position of the later entry in the list.
        index: usize,
    },
}
