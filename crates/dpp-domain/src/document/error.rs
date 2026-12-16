//! [`DocumentReferenceError`] — why a document reference was refused.

use dpp_rules::common::identifier::WebUrlRejection;
use dpp_rules::common::integrity::IntegrityRejection;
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
}
