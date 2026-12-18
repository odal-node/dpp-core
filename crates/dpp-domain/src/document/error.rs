//! [`DocumentReferenceError`] and [`DocumentListError`] — why a document reference or a list of them was refused.

// LAYOUT-DEVIATION: rule 1 counts two public types as a file that is no longer about one
// thing, and rule 14 has every error of the module live here. The two are the refusals of the
// two checked values of one module, each a few lines, and splitting one off would break
// rule 14.

use dpp_rules::common::identifier::WebUrlRejection;
use dpp_rules::common::integrity::IntegrityRejection;
use dpp_rules::common::language::LanguageTagRejection;
use dpp_rules::common::media_type::MediaTypeRejection;
use thiserror::Error;

/// Error from constructing a [`DocumentReference`](super::DocumentReference).
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentReferenceError {
    /// The link is not an absolute `http` or `https` URL with a host, in
    /// printable ASCII.
    #[error("document url '{url}' is not an absolute http(s) locator: {reason:?}")]
    Url {
        /// The value as given.
        url: String,
        /// The rule it broke.
        reason: WebUrlRejection,
    },
    /// The media type is not a bare `type/subtype` of RFC 6838 section 4.2
    /// restricted names.
    #[error("document media type '{media_type}' is not a type/subtype: {reason:?}")]
    MediaType {
        /// The value as given.
        media_type: String,
        /// The part that failed.
        reason: MediaTypeRejection,
    },
    /// The title is present and blank. Leave it out instead.
    #[error("document title is blank; leave it out instead")]
    BlankTitle,
    /// The integrity value is not one Subresource Integrity hash: `sha256`, `sha384` or
    /// `sha512`, a `-`, and the standard padded base64 of a digest of that algorithm's length.
    #[error(
        "document integrity '{integrity}' is not a single Subresource Integrity hash: {reason:?}"
    )]
    Integrity {
        /// The value as given.
        integrity: String,
        /// The part that failed.
        reason: IntegrityRejection,
    },
    /// The language is not a two-letter ISO 639-1 language and a two-letter ISO 3166-1
    /// country joined by a hyphen, such as `en-IE`.
    #[error(
        "document language '{language}' is not a language and a country such as 'en-IE': {reason:?}"
    )]
    Language {
        /// The value as given.
        language: String,
        /// The part that failed.
        reason: LanguageTagRejection,
    },
}

/// Error from constructing a [`DocumentList`](super::DocumentList).
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentListError {
    /// The list holds no reference, which states nothing, and the schema's `minItems` refuses
    /// the same list.
    #[error("a list of document references holds at least one reference")]
    Empty,
    /// A reference is stated more than once, and the schema's `uniqueItems` refuses the same
    /// list.
    #[error("the document reference at position {at} repeats an earlier one")]
    Repeated {
        /// The position of the first reference that repeats an earlier one.
        at: usize,
    },
}
