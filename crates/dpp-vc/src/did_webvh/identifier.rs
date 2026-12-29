//! The parts of a `did:webvh` DID, and the URL of its log.

use super::DidWebvhError;
use crate::did_builder::{DidWebUrlError, did_web_document_url};

/// The prefix of every `did:webvh` DID.
pub(super) const PREFIX: &str = "did:webvh:";

/// The length of the code: the base58btc of a SHA-256 multihash, which is 34 bytes that
/// always begin with the same two.
const SCID_LEN: usize = 46;

/// The HTTPS URL of the log a `did:webvh` DID names.
///
/// ```text
/// did:webvh:<code>:example.com                  https://example.com/.well-known/did.jsonl
/// did:webvh:<code>:example.com%3A3000:a:b       https://example.com:3000/a/b/did.jsonl
/// ```
///
/// The host and the port are read by the rules of [`did_web_document_url`]. The path is not:
/// `did:web` does not say what an escape in a path means, and this method does. A segment is
/// decoded once, checked, and encoded again, so `pro%64ucts` is `products`, and `%2F` and
/// `%2E%2E` are refused. An escape in the host is refused, as it is only needed for a name
/// that is not in its `xn--` form. It does no I/O.
///
/// # Errors
///
/// [`DidWebvhError::NotDidWebvh`], [`DidWebvhError::Address`] or [`DidWebvhError::PathEscape`].
pub fn did_webvh_log_url(did: &str) -> Result<String, DidWebvhError> {
    let (_, address) = parts(did)?;
    let (domain, path) = match address.split_once(':') {
        Some((domain, path)) => (domain, Some(path)),
        None => (address, None),
    };
    let at_the_root = did_web_document_url(&format!("did:web:{domain}"))?;
    let host = domain.split('%').next().unwrap_or_default();
    if !host.contains('.') {
        return Err(DidWebUrlError::InvalidHost.into());
    }
    let Some(path) = path else {
        // `did.json` becomes `did.jsonl`.
        return Ok(at_the_root + "l");
    };
    let origin = at_the_root.strip_suffix("/.well-known/did.json");
    let mut url = origin.unwrap_or_default().to_owned();
    for segment in path.split(':') {
        url.push('/');
        url.push_str(&path_segment(segment)?);
    }
    Ok(url + "/did.jsonl")
}

/// The HTTPS URL of the file with the proofs of the witnesses, beside the
/// [log](did_webvh_log_url).
///
/// Only a log whose changes witnesses approve has one, and only the log says whether it does.
///
/// # Errors
///
/// Those of [`did_webvh_log_url`].
pub fn did_webvh_witness_url(did: &str) -> Result<String, DidWebvhError> {
    let log = did_webvh_log_url(did)?;
    let folder = log.strip_suffix("did.jsonl").unwrap_or_default();
    Ok(format!("{folder}did-witness.json"))
}

/// One part of the path as the URL has it: decoded once, checked, and encoded again.
fn path_segment(segment: &str) -> Result<String, DidWebvhError> {
    let is_plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_');
    let other = |c: &char| !(c.is_ascii() && is_plain(*c as u8)) && *c != '%';
    if let Some(c) = segment.chars().find(other) {
        return Err(DidWebUrlError::DisallowedCharacter(c).into());
    }
    let decoded = decoded(segment).ok_or(DidWebvhError::PathEscape)?;
    match decoded.as_str() {
        "" => return Err(DidWebUrlError::EmptyPathSegment.into()),
        "." | ".." => return Err(DidWebUrlError::DotPathSegment.into()),
        name if name.contains(['/', '\\', '\0']) || name.trim() != name => {
            return Err(DidWebvhError::PathEscape);
        }
        _ => {}
    }
    let mut encoded = String::new();
    for byte in decoded.bytes() {
        if is_plain(byte) || byte == b'~' {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    Ok(encoded)
}

/// `segment` with every escape replaced by the byte it stands for, if that is text.
fn decoded(segment: &str) -> Option<String> {
    let mut parts = segment.split('%');
    let mut bytes = parts.next()?.as_bytes().to_vec();
    for part in parts {
        let (digits, rest) = part.split_at_checked(2)?;
        bytes.extend(hex::decode(digits).ok()?);
        bytes.extend(rest.as_bytes());
    }
    String::from_utf8(bytes).ok()
}

/// The code in `did`, once the whole DID is known to be well formed.
pub(super) fn scid(did: &str) -> Result<&str, DidWebvhError> {
    did_webvh_log_url(did)?;
    Ok(parts(did)?.0)
}

/// The code and the address of a `did:webvh` DID.
fn parts(did: &str) -> Result<(&str, &str), DidWebvhError> {
    let is_base58 = |b: u8| b.is_ascii_alphanumeric() && !matches!(b, b'0' | b'O' | b'I' | b'l');
    did.strip_prefix(PREFIX)
        .and_then(|rest| rest.split_once(':'))
        .filter(|(scid, _)| scid.len() == SCID_LEN && scid.bytes().all(is_base58))
        .ok_or(DidWebvhError::NotDidWebvh)
}
