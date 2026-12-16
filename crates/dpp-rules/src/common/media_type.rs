//! The syntax of a media type, `type/subtype`, as RFC 6838 section 4.2 writes it.
//!
//! A passport stores the media type of a document it points to, because the
//! passport is where the claim about that document is made. It is **never
//! fetched and never guessed from a link's extension**: a reader that opens the
//! link finds out what the server says, and a reader that does not still has what
//! the operator declared. This module answers one question only, whether the
//! stored text is a media type at all.
//!
//! Kept dependency-free and `no_std`, with the other syntax checks in `common`, so
//! a host and a Wasm guest read one rule.
//
// LAYOUT-DEVIATION: rule 15 counts users among a bucket's siblings inside one crate; this check's user is `dpp-domain`, and the sharing is across crates, like `identifier`'s.

/// The longest a type or a subtype may be: RFC 6838 section 4.2 allows a
/// first character and up to 126 more.
const MAX_NAME_LEN: usize = 127;

/// Why a candidate media type is not one.
///
/// Three variants rather than a `bool` because a caller names the part that
/// failed: a missing slash is a different mistake from a stray `;` in the
/// subtype, and the remedy for the second is to drop the parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaTypeRejection {
    /// No `/` between a type and a subtype.
    NoSlash,
    /// The type before the slash is empty, longer than 127 characters, does not
    /// begin with a letter or a digit, or holds a character RFC 6838 section 4.2
    /// does not allow in a name.
    InvalidType,
    /// The subtype after the slash fails the same test. A second `/`, a space and
    /// a parameter such as `; charset=utf-8` all land here, because none is a
    /// character a name may hold: the stored value is the bare `type/subtype`.
    InvalidSubtype,
}

/// A `type/subtype` media type: two restricted names, RFC 6838 section 4.2,
/// joined by one slash.
///
/// A restricted name begins with a letter or a digit and goes on with letters,
/// digits and the characters `!#$&-^_.+`, up to 127 characters in all. Letter
/// case is not significant to a reader of a media type, so it is not checked and
/// the value is stored as written.
///
/// This is a shape check, not a registry check: that `application/pdf` names a
/// registered type is IANA's to say, and `application/x-vendor-thing` passes.
/// Parameters are refused, since the value stored is the type alone.
///
/// # Errors
///
/// [`MediaTypeRejection`], naming the part that fails.
pub fn check_media_type(media_type: &str) -> Result<(), MediaTypeRejection> {
    let (kind, subtype) = media_type
        .split_once('/')
        .ok_or(MediaTypeRejection::NoSlash)?;
    if !is_restricted_name(kind) {
        return Err(MediaTypeRejection::InvalidType);
    }
    if !is_restricted_name(subtype) {
        return Err(MediaTypeRejection::InvalidSubtype);
    }
    Ok(())
}

/// Whether `media_type` is a `type/subtype` media type. See [`check_media_type`],
/// which says which part fails.
#[must_use]
pub fn is_media_type(media_type: &str) -> bool {
    check_media_type(media_type).is_ok()
}

/// RFC 6838 section 4.2: `restricted-name = restricted-name-first
/// *126restricted-name-chars`.
fn is_restricted_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && name.len() <= MAX_NAME_LEN
        && bytes.all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b))
}
