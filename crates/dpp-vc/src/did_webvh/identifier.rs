//! The parts of a `did:webvh` DID, and the URL of its log.

use super::DidWebvhError;
use crate::did_builder::{DidWebUrlError, did_web_document_url};

/// The prefix of every `did:webvh` DID.
const PREFIX: &str = "did:webvh:";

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
/// The method gives a DID the same URL as the `did:web` DID of that address, but for the
/// name of the file, so this is [`did_web_document_url`] with the code taken out, and
/// refuses what that refuses. It does no I/O.
///
/// # Errors
///
/// [`DidWebvhError::NotDidWebvh`] or [`DidWebvhError::Address`].
pub fn did_webvh_log_url(did: &str) -> Result<String, DidWebvhError> {
    let (_, address) = parts(did)?;
    let document_url = did_web_document_url(&format!("did:web:{address}"))?;
    let host = address.split([':', '%']).next().unwrap_or_default();
    if !host.contains('.') {
        return Err(DidWebUrlError::InvalidHost.into());
    }
    // `did.json` becomes `did.jsonl`.
    Ok(document_url + "l")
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
