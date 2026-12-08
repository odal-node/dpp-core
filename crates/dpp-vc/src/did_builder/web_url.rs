//! From a `did:web` DID to the URL of its DID document.

use super::DidWebUrlError;

/// The prefix of every `did:web` DID. The method specification requires it in
/// lowercase.
const PREFIX: &str = "did:web:";

/// The longest a domain name may be, in characters, without a trailing dot.
const MAX_HOST_LEN: usize = 253;

/// The longest a domain name's label may be.
const MAX_LABEL_LEN: usize = 63;

/// The HTTPS URL of the DID document a `did:web` DID names.
///
/// This is the resolution rule of the W3C CCG *did:web Method Specification*
/// (read 2026-12-03), steps 1 to 5 of "Read (Resolve)", and nothing else. It
/// does no I/O: fetching the URL, and the rules for doing it safely, are the
/// caller's (see `docs/architecture/IDENTITY.md`).
///
/// ```text
/// did:web:w3c-ccg.github.io                  https://w3c-ccg.github.io/.well-known/did.json
/// did:web:w3c-ccg.github.io:user:alice       https://w3c-ccg.github.io/user/alice/did.json
/// did:web:example.com%3A3000:user:alice      https://example.com:3000/user/alice/did.json
/// ```
///
/// For the host and port forms it is the inverse of [`did_for`](super::did_for):
/// `did_for("https://example.com:3000")` is `did:web:example.com%3A3000`, whose
/// URL is `https://example.com:3000/.well-known/did.json`. `did_for` also accepts
/// what this function refuses, and its own output is not always a DID: `http://`
/// is dropped from the base URL, so a document served over plain HTTP gets a URL
/// that is HTTPS, and an IP address makes a DID the method does not allow.
///
/// # What it refuses
///
/// Each refusal is its own [`DidWebUrlError`] variant: a DID that is not
/// `did:web` in lowercase, one with no host, a character outside the DID
/// identifier alphabet (so no DID URL: nothing after `/`, `?` or `#`), a `%`
/// escape other than the port's colon, a host that is not a domain name, a host
/// that is an IP address, a port that is not 1 to 65535, an empty path segment,
/// and a `.` or `..` segment.
///
/// **IP addresses are refused here, not left to the fetch.** The method says
/// the identifier "MUST NOT include IP addresses", so a DID that holds one is not
/// a `did:web` DID and has no document URL, whichever address it is. That also
/// covers the spellings a URL parser reads as an address (`127.1`, `2130706433`,
/// `0x7f.0.0.1`), which would otherwise pass as a host name. It is a syntax rule
/// and it is not an access rule. A domain name that *resolves* to a loopback,
/// private or link-local address passes, because only DNS can say, and this
/// function does no DNS: the fetch contract has the caller refuse those addresses
/// after resolution. `localhost` is such a name and is not refused here.
///
/// **A host label is checked for its shape, not decoded.** Each label is letters,
/// digits and inner hyphens, so a label beginning `xn--`, the mark of an encoded
/// internationalised name, passes without its Punycode being decoded. A malformed
/// one, such as the first label of `XN---Xde7c3i.example`, is returned in the URL
/// as written. URL parsers differ on such a label. The Rust `url` crate refuses the
/// URL as an invalid international domain name, so a fetch through it fails closed.
/// The `did_web_url` fuzz target holds that crate, and only that crate, to this: an
/// accepted DID's URL either parses with the host, port and path the DID names, or
/// is refused for its international name. A parser that accepts the label reads the
/// same host, lower-cased: Node's WHATWG URL parser was checked by hand, and no fuzz
/// target runs such a parser.
///
/// The host is returned as written. DNS ignores case, but a DID is compared as
/// text, so `did:web:Example.com` and `did:web:example.com` are two DIDs with one
/// URL, and a document is accepted only if its `id` is the DID that was asked for.
/// A port is returned in decimal without leading zeros.
///
/// Path segments may not contain `%` at all: the specification does not say how to
/// treat an escape in a path, and `%2F` or `%2e%2e` would let a DID name a different
/// path than the one it reads as.
pub fn did_web_document_url(did: &str) -> Result<String, DidWebUrlError> {
    let identifier = did.strip_prefix(PREFIX).ok_or(DidWebUrlError::NotDidWeb)?;
    if let Some(c) = identifier
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '%')))
    {
        return Err(DidWebUrlError::DisallowedCharacter(c));
    }

    let mut segments = identifier.split(':');
    // `split` always yields a first item.
    let authority = segments.next().unwrap_or_default();
    let (host, port) = match authority.split_once('%') {
        None => (authority, None),
        Some((host, escape)) => {
            let digits = escape
                .strip_prefix("3A")
                .or_else(|| escape.strip_prefix("3a"))
                .ok_or(DidWebUrlError::UnexpectedPercentEncoding)?;
            (host, Some(parse_port(digits)?))
        }
    };
    check_host(host)?;

    let mut url = String::from("https://");
    url.push_str(host);
    if let Some(port) = port {
        url.push(':');
        url.push_str(&port.to_string());
    }
    let mut has_path = false;
    for segment in segments {
        check_segment(segment)?;
        url.push('/');
        url.push_str(segment);
        has_path = true;
    }
    if !has_path {
        url.push_str("/.well-known");
    }
    url.push_str("/did.json");
    Ok(url)
}

/// A port from the digits after its escaped colon.
fn parse_port(digits: &str) -> Result<u16, DidWebUrlError> {
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DidWebUrlError::InvalidPort);
    }
    digits
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or(DidWebUrlError::InvalidPort)
}

/// A host that is a domain name and not an IP address.
fn check_host(host: &str) -> Result<(), DidWebUrlError> {
    if host.is_empty() {
        return Err(DidWebUrlError::MissingHost);
    }
    if host.len() > MAX_HOST_LEN {
        return Err(DidWebUrlError::InvalidHost);
    }
    for label in host.split('.') {
        let well_formed = !label.is_empty()
            && label.len() <= MAX_LABEL_LEN
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !well_formed {
            return Err(DidWebUrlError::InvalidHost);
        }
    }
    // `split` yields a last label, and the loop has held it non-empty.
    let last = host.rsplit('.').next().unwrap_or_default();
    if reads_as_a_number(last) {
        return Err(DidWebUrlError::IpAddress);
    }
    Ok(())
}

/// Whether a host's final label is a number the way a URL parser reads one:
/// decimal, or hexadecimal after `0x`. No domain name's last label is, and a
/// host whose last label is makes a parser take the whole host for an IPv4
/// address (`127.1`, `2130706433`, `0x7f.1`).
fn reads_as_a_number(label: &str) -> bool {
    let hex = label
        .strip_prefix("0x")
        .or_else(|| label.strip_prefix("0X"));
    label.bytes().all(|b| b.is_ascii_digit())
        || hex.is_some_and(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// A path segment that names itself and not its neighbour.
fn check_segment(segment: &str) -> Result<(), DidWebUrlError> {
    if segment.is_empty() {
        return Err(DidWebUrlError::EmptyPathSegment);
    }
    if segment.contains('%') {
        return Err(DidWebUrlError::UnexpectedPercentEncoding);
    }
    if segment == "." || segment == ".." {
        return Err(DidWebUrlError::DotPathSegment);
    }
    Ok(())
}
