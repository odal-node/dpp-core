//! The URL of a log.

use super::super::{DidWebvhError, did_webvh_log_url, did_webvh_witness_url};
use crate::did_builder::DidWebUrlError;

const SCID: &str = "QmdmPkUdYzbr9txmx8gM2rsHPgr5L6m3gHjJGAf4vUFoGE";

#[test]
fn the_url_is_that_of_the_specification() {
    for (address, url) in [
        ("example.com", "https://example.com/.well-known/did.jsonl"),
        (
            "issuer.example.com",
            "https://issuer.example.com/.well-known/did.jsonl",
        ),
        (
            "example.com:dids:issuer",
            "https://example.com/dids/issuer/did.jsonl",
        ),
        (
            "example.com%3A3000:dids:issuer",
            "https://example.com:3000/dids/issuer/did.jsonl",
        ),
        // Each part of the path is decoded once and encoded again.
        (
            "example.com:pro%64ucts:a%20b",
            "https://example.com/products/a%20b/did.jsonl",
        ),
        (
            "example.com%3a3000:caf%c3%a9:%7Eanna:100%25",
            "https://example.com:3000/caf%C3%A9/~anna/100%25/did.jsonl",
        ),
        ("example.com:%252F", "https://example.com/%252F/did.jsonl"),
    ] {
        let did = format!("did:webvh:{SCID}:{address}");
        assert_eq!(did_webvh_log_url(&did).as_deref(), Ok(url));
        let beside_it = url.replace("did.jsonl", "did-witness.json");
        assert_eq!(did_webvh_witness_url(&did), Ok(beside_it));
    }
}

#[test]
fn what_is_not_a_did_webvh_has_no_url() {
    for did in [
        String::new(),
        "did:web:example.com".to_owned(),
        "did:webvh:example.com".to_owned(),
        format!("did:webvh:{SCID}"),
        format!("DID:webvh:{SCID}:example.com"),
        format!("did:webvh:{}:example.com", &SCID[1..]),
        format!("did:webvh:{}0:example.com", &SCID[1..]),
        "did:webvh:{SCID}:example.com".to_owned(),
    ] {
        assert_eq!(
            did_webvh_log_url(&did),
            Err(DidWebvhError::NotDidWebvh),
            "{did}"
        );
    }
    for (address, reason) in [
        ("", DidWebUrlError::MissingHost),
        ("localhost", DidWebUrlError::InvalidHost),
        ("localhost%3A3000", DidWebUrlError::InvalidHost),
        ("127.0.0.1", DidWebUrlError::IpAddress),
        ("example.com:..", DidWebUrlError::DotPathSegment),
        ("example.com:a:%2e%2E", DidWebUrlError::DotPathSegment),
        ("example.com:%2e", DidWebUrlError::DotPathSegment),
        ("example.com:", DidWebUrlError::EmptyPathSegment),
        ("example.com::a", DidWebUrlError::EmptyPathSegment),
        ("example.com:a/b", DidWebUrlError::DisallowedCharacter('/')),
        ("example.com:é", DidWebUrlError::DisallowedCharacter('é')),
        ("ex%61mple.com", DidWebUrlError::UnexpectedPercentEncoding),
        ("example.com#key", DidWebUrlError::DisallowedCharacter('#')),
    ] {
        let did = format!("did:webvh:{SCID}:{address}");
        assert_eq!(did_webvh_log_url(&did), Err(reason.into()), "{did}");
    }
    for path in [
        "a%2Fb", "a%5cb", "a%00", "%20a", "a%0A", "a%", "a%4", "a%4g", "a%FF",
    ] {
        let did = format!("did:webvh:{SCID}:example.com:{path}");
        assert_eq!(
            did_webvh_log_url(&did),
            Err(DidWebvhError::PathEscape),
            "{did}"
        );
    }
}
