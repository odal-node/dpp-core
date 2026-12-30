#![no_main]
//! Fuzz `did:web` document URLs returned by the verifier-facing URL builder.
//! Bytes come from untrusted DID strings, both with and without the method prefix.
//! Property: every accepted result parses as an HTTPS URL with a domain host, no
//! userinfo, query or fragment, and components that agree with the DID, or is
//! refused by the URL parser as an invalid international domain name.
//!
//! The one refusal allowed: the builder checks a host label's shape and does not
//! decode an `xn--` label's Punycode, so a malformed one passes it, and the URL
//! parser then refuses the URL. A client never fetches such a URL, so it fails
//! closed (#748). Any other refusal is a finding.

use libfuzzer_sys::fuzz_target;
use url::{Host, ParseError, Url};

fn expected_components(did: &str) -> Option<(String, Option<u16>, String)> {
    let identifier = did.strip_prefix("did:web:")?;
    let mut segments = identifier.split(':');
    let authority = segments.next()?;
    let (host, port) = match authority
        .split_once("%3A")
        .or_else(|| authority.split_once("%3a"))
    {
        Some((host, port)) => (host, Some(port.parse().ok()?)),
        None => (authority, None),
    };
    let path_segments: Vec<_> = segments.collect();
    let path = if path_segments.is_empty() {
        "/.well-known".to_owned()
    } else {
        format!("/{}", path_segments.join("/"))
    };
    Some((host.to_ascii_lowercase(), port, format!("{path}/did.json")))
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let prefixed = format!("did:web:{text}");
    for did in [text, prefixed.as_str()] {
        let Ok(document_url) = dpp_vc::did_web_document_url(did) else {
            continue;
        };
        let parsed = match Url::parse(&document_url) {
            Ok(parsed) => parsed,
            // Fails closed: see the module docs.
            Err(ParseError::IdnaError) => continue,
            Err(error) => panic!("{did:?} gave {document_url:?}: {error}"),
        };
        let (expected_host, expected_port, expected_path) = expected_components(did)
            .unwrap_or_else(|| panic!("accepted DID has no expected components: {did:?}"));
        assert_eq!(parsed.scheme(), "https", "{did:?}");
        let Some(Host::Domain(host)) = parsed.host() else {
            panic!("{did:?} produced a non-domain host: {document_url:?}");
        };
        assert_eq!(host, expected_host, "{did:?} -> {document_url:?}");
        assert!(parsed.username().is_empty(), "{did:?} -> {document_url:?}");
        assert_eq!(parsed.password(), None, "{did:?} -> {document_url:?}");
        assert_eq!(parsed.query(), None, "{did:?} -> {document_url:?}");
        assert_eq!(parsed.fragment(), None, "{did:?} -> {document_url:?}");
        assert!(parsed.path().ends_with("/did.json"), "{did:?}");
        assert_eq!(
            parsed.port_or_known_default(),
            Some(expected_port.unwrap_or(443))
        );
        assert_eq!(parsed.path(), expected_path, "{did:?} -> {document_url:?}");
    }
});
