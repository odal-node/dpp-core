//! Why a text keyed by language was refused ([`LocalizedTextError`]), and why a schema's mark for one
//! was ([`LanguageMapMarkError`]).

use dpp_rules::common::language::LanguageTagRejection;
use thiserror::Error;

/// Error from constructing a [`LocalizedText`](super::LocalizedText).
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum LocalizedTextError {
    /// The text holds no entry, which states nothing.
    #[error("a text keyed by language holds at least one entry")]
    Empty,
    /// A key is not a language tag: a two-letter ISO 639-1 language, a hyphen and a two-letter
    /// ISO 3166-1 country, such as `en-IE`.
    #[error("language tag '{tag}' is not a language and a country such as 'en-IE': {reason:?}")]
    Tag {
        /// The key as given.
        tag: String,
        /// The part that failed.
        reason: LanguageTagRejection,
    },
    /// Two keys are one tag written in two letter cases, such as `en-IE` and `EN-ie`.
    #[error("language tag '{tag}' is stated twice, in different letter case")]
    RepeatedTag {
        /// The tag in canonical case.
        tag: String,
    },
    /// The text of an entry is empty or only whitespace, which states nothing.
    #[error("the text for language '{tag}' is blank")]
    BlankText {
        /// The tag in canonical case.
        tag: String,
    },
}

/// Why the `x-multilingual` mark on a schema node cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum LanguageMapMarkError {
    /// The mark is there and is not `true`.
    #[error(
        "sets `x-multilingual` to something other than true, which is a flag and is false by being \
         left out"
    )]
    NotTrue,
    /// The marked node also describes members.
    #[error(
        "marks a field `x-multilingual` and gives it `{0}`, but a language map has no members of its \
         own"
    )]
    HasMembers(&'static str),
}
