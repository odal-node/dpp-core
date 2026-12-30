//! Why no header can be built from a passport.

use crate::catalog::Granularity;
use crate::identifier::ActorIdentifierError;

/// Why a passport has no header.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PassportHeaderError {
    /// A draft has not been issued, so there is nothing for a header to describe.
    #[error("a draft passport has no header")]
    Draft,
    /// A mandatory member has no value to take.
    #[error("`{member}` is missing: {reason}")]
    Missing {
        /// The member, as the standard names it.
        member: &'static str,
        /// What the passport does not hold.
        reason: &'static str,
    },
    /// An operator or facility identifier is recorded and cannot be written.
    #[error("`{member}` cannot be written: {source}")]
    Identifier {
        /// The member, as the standard names it.
        member: &'static str,
        /// What is wrong with the identifier.
        source: ActorIdentifierError,
    },
    /// A value is recorded for a member, and the passport says something else.
    #[error("`{member}` contradicts the passport: {reason}")]
    Contradiction {
        /// The member, as the standard names it.
        member: &'static str,
        /// What does not agree.
        reason: &'static str,
    },
    /// The level of the passport's identifier is not the one an act fixes.
    #[error("`granularity`: {0}")]
    Granularity(#[from] GranularityConflict),
}

/// A passport states one level and an act fixes another for its product group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the passport is at {stated:?} level, but an act fixes {fixed:?}")]
pub struct GranularityConflict {
    /// The level of the passport's identifier.
    pub stated: Granularity,
    /// The level the act fixes.
    pub fixed: Granularity,
}
