//! The URL of a log.

use super::super::{DidWebvhError, did_webvh_log_url};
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
    ] {
        let did = format!("did:webvh:{SCID}:{address}");
        assert_eq!(did_webvh_log_url(&did).as_deref(), Ok(url));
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
        ("example.com#key", DidWebUrlError::DisallowedCharacter('#')),
    ] {
        let did = format!("did:webvh:{SCID}:{address}");
        assert_eq!(did_webvh_log_url(&did), Err(reason.into()), "{did}");
    }
}
