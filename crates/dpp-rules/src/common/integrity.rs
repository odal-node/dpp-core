//! The syntax of a document integrity value, in the W3C Subresource Integrity form
//! `<algorithm>-<base64 digest>`.
//!
//! A passport that points to a document may state the digest the document is expected to
//! have, so a reader who fetches it can tell whether it is the document the operator meant.
//! The value is **stored, never computed and never checked against the document**: nothing
//! here hashes anything. This module answers one question only, whether the stored text has
//! the shape of such a digest, which takes an algorithm prefix and a base64 string of the
//! length that algorithm gives, and no hash function.
//!
//! Subresource Integrity itself allows several space-separated hashes, each with options, and
//! the URL-safe base64 alphabet. This check takes the narrow form: **one** hash, in the
//! **standard, padded** base64 alphabet, with the algorithm in lower case. A value in the
//! wider form is refused, not rewritten. The algorithm travels in the value, so a move to a
//! stronger one needs no new field.
//!
//! Kept dependency-free and `no_std`, with the other syntax checks in `common`, so a host and
//! a Wasm guest read one rule.
//
// LAYOUT-DEVIATION: rule 15 counts users among a bucket's siblings inside one crate; this check's user is `dpp-domain`, and the sharing is across crates, like `identifier`'s.

/// Why a candidate integrity value is not a single Subresource Integrity hash.
///
/// Two variants rather than a `bool` because a caller names the part that failed: an
/// algorithm that is not offered is mended by choosing another, and a digest of the wrong
/// length by hashing again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityRejection {
    /// There is no `-` between an algorithm and a digest, or the algorithm before it is not
    /// one of `sha256`, `sha384` and `sha512`, written in lower case.
    Algorithm,
    /// The digest is not the standard base64 of the length the algorithm gives: 44
    /// characters ending in one `=` for `sha256`, 64 and no padding for `sha384`, and 88
    /// ending in `==` for `sha512`. A space, a list of several hashes, an option after the
    /// digest and the URL-safe alphabet all land here.
    Digest,
}

/// One hash in the Subresource Integrity syntax: `sha256`, `sha384` or `sha512`, a `-`, and
/// the standard padded base64 of a digest of exactly that algorithm's length.
///
/// This is a shape check. That the digest is the document's is for a reader who fetches the
/// document to find out. Padding bits are not checked: the length and the alphabet are.
///
/// # Errors
///
/// [`IntegrityRejection`], naming the part that fails.
pub fn check_integrity(integrity: &str) -> Result<(), IntegrityRejection> {
    let (algorithm, digest) = integrity
        .split_once('-')
        .ok_or(IntegrityRejection::Algorithm)?;
    // The characters before the padding, and the padding itself.
    let (data_len, padding) = match algorithm {
        "sha256" => (43, 1),
        "sha384" => (64, 0),
        "sha512" => (86, 2),
        _ => return Err(IntegrityRejection::Algorithm),
    };
    let bytes = digest.as_bytes();
    let well_formed = bytes.len() == data_len + padding
        && bytes[..data_len].iter().all(|b| is_base64_digit(*b))
        && bytes[data_len..].iter().all(|b| *b == b'=');
    if well_formed {
        Ok(())
    } else {
        Err(IntegrityRejection::Digest)
    }
}

/// Whether `integrity` is one Subresource Integrity hash. See [`check_integrity`], which says
/// which part fails.
#[must_use]
pub fn is_integrity(integrity: &str) -> bool {
    check_integrity(integrity).is_ok()
}

/// A character of the standard base64 alphabet, RFC 4648 section 4, without the padding.
const fn is_base64_digit(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/'
}
