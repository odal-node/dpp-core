//! [`DocumentReference`] — a link to a document, with the media type it is stored under.

use dpp_rules::common::identifier::check_web_locator;
use dpp_rules::common::integrity::check_integrity;
use dpp_rules::common::media_type::check_media_type;
use serde::{Deserialize, Serialize};

use super::error::DocumentReferenceError;

/// A reference to one document: its locator, its media type and, optionally, a title and the
/// digest the document is expected to have.
///
/// The typed form of a pointer a passport used to hold as a bare link. A bare link
/// says where a document is and nothing about what it is, so a reader had to open
/// it to find out. The media type is part of the claim the passport makes, and it
/// is what a registry asks for.
///
/// - **`url`** is a locator: it is followed, never compared, so it takes the scheme
///   in any letter case ([`check_web_locator`]).
/// - **`media_type`** is **stored, never fetched and never guessed from the
///   extension of the link**. It is a bare `type/subtype` ([`check_media_type`]);
///   the document at the other end may be served under another one, and the
///   passport still states what its operator declared.
/// - **`title`** names the document for a reader, and is left out when there is no
///   name to give.
/// - **`integrity`** is the digest the document at the link is expected to have, in the W3C
///   Subresource Integrity syntax `<algorithm>-<base64 digest>` ([`check_integrity`]): `sha256`,
///   `sha384` or `sha512`, a `-`, and the standard padded base64 of a digest of that
///   algorithm's length. **Stored, never computed and never checked against the document**:
///   nothing here hashes or fetches anything. The narrow form only, which is **one** hash in
///   the standard alphabet with the algorithm in lower case; the wider forms Subresource
///   Integrity allows (several hashes, options, the URL-safe alphabet) are refused. The
///   algorithm travels in the value, so a move to a stronger one needs no new member. Left
///   out when the operator states none.
///
/// Valid by construction and valid on read: [`DocumentReference::new`] and
/// deserialisation run the same checks, so a stored reference that could not have
/// been built cannot be read. A reader tolerates a member it does not know, so a
/// reference a later build writes with more in it still reads here.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "Wire")]
pub struct DocumentReference {
    url: String,
    media_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    integrity: Option<String>,
}

/// The stored shape of a [`DocumentReference`], read before it is checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wire {
    url: String,
    media_type: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    integrity: Option<String>,
}

impl TryFrom<Wire> for DocumentReference {
    type Error = DocumentReferenceError;

    fn try_from(wire: Wire) -> Result<Self, Self::Error> {
        Self::new(wire.url, wire.media_type, wire.title, wire.integrity)
    }
}

impl DocumentReference {
    /// Build a reference, refusing a link that is not an absolute `http` or `https`
    /// locator, a media type that is not a `type/subtype`, a blank title and an
    /// integrity value that is not one Subresource Integrity hash.
    ///
    /// The values are kept as given: a locator is stored as it was written, and a
    /// media type keeps its letter case.
    ///
    /// # Errors
    ///
    /// [`DocumentReferenceError`], naming the first member that fails.
    pub fn new(
        url: impl Into<String>,
        media_type: impl Into<String>,
        title: Option<String>,
        integrity: Option<String>,
    ) -> Result<Self, DocumentReferenceError> {
        let url = url.into();
        let media_type = media_type.into();
        check_web_locator(&url).map_err(|reason| DocumentReferenceError::Url {
            url: url.clone(),
            reason,
        })?;
        check_media_type(&media_type).map_err(|reason| DocumentReferenceError::MediaType {
            media_type: media_type.clone(),
            reason,
        })?;
        if title.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err(DocumentReferenceError::BlankTitle);
        }
        if let Some(integrity) = integrity.as_deref() {
            check_integrity(integrity).map_err(|reason| DocumentReferenceError::Integrity {
                integrity: integrity.to_owned(),
                reason,
            })?;
        }
        Ok(Self {
            url,
            media_type,
            title,
            integrity,
        })
    }

    /// Where the document is.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The media type the operator declared for the document, as written.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// The document's title, where one was given.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The digest the document is expected to have, as written: one Subresource Integrity
    /// hash. Never computed and never checked against the document.
    #[must_use]
    pub fn integrity(&self) -> Option<&str> {
        self.integrity.as_deref()
    }
}
