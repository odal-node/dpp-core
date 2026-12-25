//! `did_web_document_url`: the specification's own examples, the round trip with
//! `did_for`, and each refusal.

use crate::did_builder::{DidWebUrlError, did_for, did_web_document_url};

/// The three resolutions the specification's "Create (Register)" section prints,
/// and the one its path considerations print, as written there (read 2026-12-03).
#[test]
fn the_specifications_own_examples_resolve_as_it_prints_them() {
    for (did, url) in [
        (
            "did:web:w3c-ccg.github.io",
            "https://w3c-ccg.github.io/.well-known/did.json",
        ),
        (
            "did:web:w3c-ccg.github.io:user:alice",
            "https://w3c-ccg.github.io/user/alice/did.json",
        ),
        (
            "did:web:example.com%3A3000:user:alice",
            "https://example.com:3000/user/alice/did.json",
        ),
        (
            "did:web:example.com:u:bob",
            "https://example.com/u/bob/did.json",
        ),
    ] {
        assert_eq!(did_web_document_url(did).as_deref(), Ok(url), "{did}");
    }
}

/// The specification's "Example Web Method DIDs", all three, are DIDs the function
/// accepts, including the port form with no path.
#[test]
fn the_specifications_example_dids_are_accepted() {
    assert_eq!(
        did_web_document_url("did:web:example.com%3A3000").as_deref(),
        Ok("https://example.com:3000/.well-known/did.json")
    );
    for did in [
        "did:web:w3c-ccg.github.io",
        "did:web:w3c-ccg.github.io:user:alice",
    ] {
        assert!(did_web_document_url(did).is_ok(), "{did}");
    }
}

/// The host and port forms are what `did_for` writes, so they round-trip: the URL
/// of `did_for(base)` is `base`'s authority, over HTTPS, at the well-known path.
#[test]
fn it_inverts_did_for_for_the_host_and_port_forms() {
    for (base_url, authority) in [
        ("https://example.com", "example.com"),
        ("https://example.com/", "example.com"),
        (
            "https://id.example.com/issuers/42?x=1#top",
            "id.example.com",
        ),
        ("https://example.com:3000", "example.com:3000"),
        ("https://example.com:3000/path", "example.com:3000"),
        ("https://xn--bcher-kva.example", "xn--bcher-kva.example"),
    ] {
        assert_eq!(
            did_web_document_url(&did_for(base_url)),
            Ok(format!("https://{authority}/.well-known/did.json")),
            "{base_url}"
        );
    }
}

/// URI port syntax sets no limit on leading zeros, and `did_for` keeps the digits as
/// written, so a zero-padded port still resolves to the same port in decimal.
#[test]
fn a_zero_padded_port_resolves_to_its_decimal_port() {
    let did = did_for("https://example.com:000080");
    assert_eq!(did, "did:web:example.com%3A000080");
    assert_eq!(
        did_web_document_url(&did).as_deref(),
        Ok("https://example.com:80/.well-known/did.json")
    );
}

/// `did_for` drops the scheme, so an `http://` base URL gets the URL of an HTTPS
/// document. This pins what `did_for` does today, which is the open question of
/// whether it should refuse such a base URL, and it shows the DID is the same.
#[test]
fn an_http_base_url_is_resolved_over_https() {
    assert_eq!(
        did_for("http://example.com:8080"),
        "did:web:example.com%3A8080"
    );
    assert_eq!(
        did_web_document_url(&did_for("http://example.com:8080")).as_deref(),
        Ok("https://example.com:8080/.well-known/did.json")
    );
}

/// The DID is published, so what stands before the host is no part of it: not a scheme in
/// capitals, and not the password a base URL was configured with.
#[test]
fn only_the_host_of_a_base_url_reaches_the_did() {
    for base in [
        "https://example.com:8443",
        "HTTPS://example.com:8443/",
        "https://admin:secret@example.com:8443/path",
        "https://a@b@example.com:8443?next=https://other.example",
        "example.com:8443?next=https://other.example",
    ] {
        assert_eq!(did_for(base), "did:web:example.com%3A8443", "{base}");
    }
}

/// What `did_for` makes of a base URL that is an IP address is not a DID the method
/// allows, and the function says so rather than building a URL for it.
#[test]
fn a_did_for_ip_base_url_has_no_document_url() {
    assert_eq!(
        did_web_document_url(&did_for("https://127.0.0.1:8443")),
        Err(DidWebUrlError::IpAddress)
    );
    assert_eq!(
        did_web_document_url(&did_for("https://[::1]:8443")),
        Err(DidWebUrlError::DisallowedCharacter('['))
    );
}

/// What the method leaves open and the function therefore accepts: a lower-case
/// escape, a leading-zero port written plainly, a host's case kept as written, and
/// a name that resolves to loopback (only DNS can say, and this does no DNS).
#[test]
fn what_the_method_allows_is_accepted() {
    for (did, url) in [
        (
            "did:web:example.com%3a3000",
            "https://example.com:3000/.well-known/did.json",
        ),
        (
            "did:web:example.com%3A0443",
            "https://example.com:443/.well-known/did.json",
        ),
        (
            "did:web:example.com%3A65535",
            "https://example.com:65535/.well-known/did.json",
        ),
        (
            "did:web:Example.COM",
            "https://Example.COM/.well-known/did.json",
        ),
        (
            "did:web:localhost%3A8080",
            "https://localhost:8080/.well-known/did.json",
        ),
        (
            "did:web:example.com:a-b:c_d:e.f",
            "https://example.com/a-b/c_d/e.f/did.json",
        ),
    ] {
        assert_eq!(did_web_document_url(did).as_deref(), Ok(url), "{did}");
    }
}

#[test]
fn host_length_accepts_253_octets_and_rejects_254() {
    let host = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    assert_eq!(host.len(), 253);

    assert_eq!(
        did_web_document_url(&format!("did:web:{host}")),
        Ok(format!("https://{host}/.well-known/did.json"))
    );
    assert_eq!(
        refused(&format!("did:web:{host}e")),
        DidWebUrlError::InvalidHost
    );
}

fn refused(did: &str) -> DidWebUrlError {
    did_web_document_url(did).expect_err(did)
}

#[test]
fn a_did_that_is_not_did_web_is_refused() {
    for did in [
        "",
        "example.com",
        "did:web",
        "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
        "did:webs:example.com",
        "DID:WEB:example.com",
        "did:Web:example.com",
        "https://example.com/.well-known/did.json",
    ] {
        assert_eq!(refused(did), DidWebUrlError::NotDidWeb, "{did:?}");
    }
}

#[test]
fn a_did_with_no_host_is_refused() {
    for did in ["did:web:", "did:web::a", "did:web:%3A80", "did:web::"] {
        assert_eq!(refused(did), DidWebUrlError::MissingHost, "{did:?}");
    }
}

/// A DID URL, user information, a bracketed address, Unicode and white space are
/// all outside the identifier alphabet, whatever else is wrong with them.
#[test]
fn a_character_outside_the_identifier_alphabet_is_refused() {
    for (did, c) in [
        ("did:web:example.com/a", '/'),
        ("did:web:example.com#key-1", '#'),
        ("did:web:example.com?x=1", '?'),
        ("did:web:example.com:a#key-1", '#'),
        ("did:web:user@example.com", '@'),
        ("did:web:[::1]", '['),
        ("did:web:example.com\\a", '\\'),
        ("did:web:example.com ", ' '),
        ("did:web:example.com%3A+80", '+'),
        ("did:web:exämple.com", 'ä'),
        ("did:web:example.com:a\nb", '\n'),
    ] {
        assert_eq!(
            refused(did),
            DidWebUrlError::DisallowedCharacter(c),
            "{did:?}"
        );
    }
}

#[test]
fn a_percent_escape_other_than_the_ports_colon_is_refused() {
    for did in [
        "did:web:example.com%2F",
        "did:web:exa%41mple.com",
        "did:web:%5B%3A%3A1%5D",
        "did:web:example.com%3",
        "did:web:example.com%",
        "did:web:example.com:a%2Fb",
        "did:web:example.com:%2e%2e",
        "did:web:example.com:a%3Ab",
    ] {
        assert_eq!(
            refused(did),
            DidWebUrlError::UnexpectedPercentEncoding,
            "{did:?}"
        );
    }
}

#[test]
fn a_host_that_is_not_a_domain_name_is_refused() {
    let label_64 = "a".repeat(64);
    let long_host = format!("{0}.{0}.{0}.{0}.com", "a".repeat(62));
    for did in [
        "did:web:-a.com".to_owned(),
        "did:web:a-.com".to_owned(),
        "did:web:a..com".to_owned(),
        "did:web:.a.com".to_owned(),
        "did:web:a.com.".to_owned(),
        "did:web:a_b.com".to_owned(),
        format!("did:web:{label_64}.com"),
        format!("did:web:{long_host}"),
    ] {
        assert_eq!(refused(&did), DidWebUrlError::InvalidHost, "{did}");
    }
    assert!(did_web_document_url(&format!("did:web:{}.com", "a".repeat(63))).is_ok());
}

/// The method says the identifier MUST NOT include IP addresses. The spellings a
/// URL parser reads as one are included: a client that fetches `https://127.1/`
/// connects to loopback.
#[test]
fn an_ip_address_is_refused_in_every_spelling_a_url_parser_reads() {
    for did in [
        "did:web:127.0.0.1",
        "did:web:127.0.0.1%3A8080",
        "did:web:10.0.0.1:a",
        "did:web:169.254.169.254",
        "did:web:8.8.8.8",
        "did:web:127.1",
        "did:web:1.2.3",
        "did:web:2130706433",
        "did:web:017700000001",
        "did:web:0x7f.0.0.1",
        "did:web:0X7F000001",
        "did:web:0x",
        "did:web:example.123",
        "did:web:2001:db8::1",
    ] {
        assert_eq!(refused(did), DidWebUrlError::IpAddress, "{did}");
    }
    // A name that only starts with digits, or has digits inside its last label, is a name.
    for did in [
        "did:web:1.example.com",
        "did:web:example.c0m",
        "did:web:3com.com",
    ] {
        assert!(did_web_document_url(did).is_ok(), "{did}");
    }
}

#[test]
fn a_port_that_is_not_1_to_65535_is_refused() {
    for did in [
        "did:web:example.com%3A",
        "did:web:example.com%3Aabc",
        "did:web:example.com%3A0",
        "did:web:example.com%3A00000",
        "did:web:example.com%3A65536",
        "did:web:example.com%3A0000065536",
        "did:web:example.com%3A123456",
        "did:web:example.com%3A-1",
        "did:web:example.com%3A80%3A81",
        "did:web:example.com%3A80a",
    ] {
        assert_eq!(refused(did), DidWebUrlError::InvalidPort, "{did}");
    }
}

#[test]
fn an_empty_path_segment_is_refused() {
    for did in [
        "did:web:example.com:",
        "did:web:example.com::a",
        "did:web:example.com:a:",
        "did:web:example.com:a::b",
    ] {
        assert_eq!(refused(did), DidWebUrlError::EmptyPathSegment, "{did}");
    }
}

#[test]
fn a_dot_path_segment_is_refused() {
    for did in [
        "did:web:example.com:.",
        "did:web:example.com:..",
        "did:web:example.com:a:..:b",
        "did:web:example.com:a:.:b",
    ] {
        assert_eq!(refused(did), DidWebUrlError::DotPathSegment, "{did}");
    }
    // Three dots is a name, not a dot segment.
    assert!(did_web_document_url("did:web:example.com:...").is_ok());
}

/// Whatever the function accepts is an HTTPS URL that ends in `did.json`, and has
/// no way to have been given another scheme, a query, a fragment or user information.
#[test]
fn every_accepted_did_gives_a_plain_https_url_to_a_did_json() {
    for did in [
        "did:web:example.com",
        "did:web:example.com%3A8443:a:b",
        "did:web:a.b.c.d.example.org:x",
    ] {
        let url = did_web_document_url(did).expect(did);
        assert!(url.starts_with("https://"), "{url}");
        assert!(url.ends_with("/did.json"), "{url}");
        assert!(!url.contains(['?', '#', '@', '\\']), "{url}");
        assert!(!url["https://".len()..].contains("//"), "{url}");
    }
}
