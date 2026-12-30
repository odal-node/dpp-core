//! The product identifier check: each EN 18219:2026 clause 5 scheme on its own,
//! because the three are alternatives.

use super::super::*;
use dpp_plugin_traits::PluginError;
use serde_json::{Value, json};

fn pi_errors(identifier: Value) -> Vec<(String, String)> {
    let input = json!({ "productIdentifier": identifier });
    match Validator::new(&input)
        .require_product_identifier("productIdentifier")
        .finish()
    {
        Ok(()) => vec![],
        Err(PluginError::ValidationErrors(errors)) => {
            errors.into_iter().map(|e| (e.field, e.code)).collect()
        }
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn every_clause_5_scheme_is_accepted() {
    for identifier in [
        json!({ "scheme": "gs1", "gtin": "09506000134352" }),
        json!({ "scheme": "identificationLink", "url": "https://id.acme.example.com/p/1" }),
        json!({ "scheme": "did", "did": "did:web:acme.example.com:p:1" }),
    ] {
        assert!(
            pi_errors(identifier.clone()).is_empty(),
            "scheme 2 and 3 carry no GTIN and must still pass: {identifier}"
        );
    }
}

#[test]
fn a_scheme_2_identifier_is_not_asked_for_a_gtin() {
    // The regression that mattered: requiring a GTIN unconditionally rejected
    // exactly the passports the identifier work introduced.
    let errors = pi_errors(json!({ "scheme": "did", "did": "did:web:acme.example.com" }));
    assert!(
        !errors.iter().any(|(field, _)| field.contains("gtin")),
        "a DID-identified product was asked for a GTIN: {errors:?}"
    );
}

#[test]
fn the_branch_field_is_required_by_its_own_scheme() {
    assert_eq!(
        pi_errors(json!({ "scheme": "gs1" })),
        vec![("/productIdentifier/gtin".to_owned(), "missing".to_owned())]
    );
    assert_eq!(
        pi_errors(json!({ "scheme": "identificationLink" })),
        vec![("/productIdentifier/url".to_owned(), "missing".to_owned())]
    );
    assert_eq!(
        pi_errors(json!({ "scheme": "did" })),
        vec![("/productIdentifier/did".to_owned(), "missing".to_owned())]
    );
}

#[test]
fn a_malformed_branch_value_is_refused_per_scheme() {
    // GS1 keeps the check-digit test the bare `gtin` field used to get.
    assert_eq!(
        pi_errors(json!({ "scheme": "gs1", "gtin": "09506000134353" })),
        vec![("/productIdentifier/gtin".to_owned(), "checksum".to_owned())]
    );
    assert_eq!(
        pi_errors(json!({ "scheme": "gs1", "gtin": "12-34" })),
        vec![("/productIdentifier/gtin".to_owned(), "format".to_owned())]
    );
    assert_eq!(
        pi_errors(json!({ "scheme": "identificationLink", "url": "acme.example.com" })),
        vec![("/productIdentifier/url".to_owned(), "format".to_owned())]
    );
    assert_eq!(
        pi_errors(json!({ "scheme": "did", "did": "did:key:z6Mk" })),
        vec![("/productIdentifier/did".to_owned(), "format".to_owned())]
    );
}

#[test]
fn a_carrier_shaped_value_with_nothing_to_resolve_is_refused() {
    // 🚨 These four passed. The plugin tier tested a prefix and a non-empty
    // remainder, so a URL with no authority and a DID with a space in it were
    // both accepted here while `dpp_domain::ProductIdentifier` refused them —
    // and the plugin is the *first* thing to see product group data, so the
    // weaker of the two copies was the one on the outside. Both tiers now call
    // `dpp_rules::common::identifier`.
    for url in [
        "https:///acme/1",
        "https://?q=1",
        "https://",
        "https://ac me.example.com",
    ] {
        assert_eq!(
            pi_errors(json!({ "scheme": "identificationLink", "url": url })),
            vec![("/productIdentifier/url".to_owned(), "format".to_owned())],
            "{url} has no host to resolve"
        );
    }
    for did in [
        "did:web: ",
        "did:web:",
        "did:web:acme:",
        "did:web:ac%2zme",
        "did:web",
    ] {
        assert_eq!(
            pi_errors(json!({ "scheme": "did", "did": did })),
            vec![("/productIdentifier/did".to_owned(), "format".to_owned())],
            "{did} is not a resolvable DID"
        );
    }
}

/// The messages the plugin reports for `identifier`, in order.
fn pi_messages(identifier: Value) -> Vec<String> {
    let input = json!({ "productIdentifier": identifier });
    match Validator::new(&input)
        .require_product_identifier("productIdentifier")
        .finish()
    {
        Ok(()) => vec![],
        Err(PluginError::ValidationErrors(errors)) => {
            errors.into_iter().map(|e| e.message).collect()
        }
        Err(other) => panic!("unexpected error: {other:?}"),
    }
}

/// 🚨 A link outside printable ASCII is refused with its remedy, the same as the
/// domain type refuses it, and never converted.
///
/// EN 18219:2026 clause 4.3.2 makes a unique identifier an ISO/IEC 646 string. The
/// plugin is the first thing to see product group data, so a link it accepted
/// would be stored under two spellings, raw and percent-encoded, as if they were
/// two identifiers.
#[test]
fn a_link_outside_printable_ascii_is_refused_with_its_remedy() {
    for (url, remedy) in [
        // A raw non-ASCII host: written in punycode instead.
        ("https://exämple.com/item", "punycode"),
        // A raw non-ASCII path: percent-encoded.
        ("https://example.com/ü", "percent-encode"),
        // The same two elsewhere in the link.
        ("https://example.com/?q=é", "percent-encode"),
        ("https://üser@example.com/", "percent-encode"),
        ("https://user@exämple.com/", "punycode"),
    ] {
        assert_eq!(
            pi_errors(json!({ "scheme": "identificationLink", "url": url })),
            vec![("/productIdentifier/url".to_owned(), "format".to_owned())],
            "{url} is not printable ASCII"
        );
        let messages = pi_messages(json!({ "scheme": "identificationLink", "url": url }));
        assert!(
            messages[0].contains(remedy),
            "the message for {url} does not name the remedy ({remedy}): {}",
            messages[0]
        );
    }

    // The same links written as the standard asks are accepted.
    for url in [
        "https://example.com/%C3%BC",
        "https://xn--exmple-cua.com/item",
        "https://xn--exmple-cua.com/%C3%BC?q=%C3%A9",
    ] {
        assert!(
            pi_errors(json!({ "scheme": "identificationLink", "url": url })).is_empty(),
            "{url} is printable ASCII and was refused"
        );
    }
}

#[test]
fn an_unmapped_scheme_is_refused_rather_than_skipped() {
    // 🚨 The `passport_id` case. A scheme nobody has mapped is where an
    // invented identifier passes unexamined, so it must fail rather than
    // fall through to "no branch to check".
    assert_eq!(
        pi_errors(json!({ "scheme": "passport_id", "value": "0199...uuid" })),
        vec![("/productIdentifier/scheme".to_owned(), "unknown".to_owned())]
    );
}

#[test]
fn an_absent_or_headless_identifier_is_refused() {
    let empty = json!({});
    let missing = match Validator::new(&empty)
        .require_product_identifier("productIdentifier")
        .finish()
    {
        Err(PluginError::ValidationErrors(e)) => e,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(missing[0].field, "/productIdentifier");
    assert_eq!(missing[0].code, "missing");

    assert_eq!(
        pi_errors(json!({ "gtin": "09506000134352" })),
        vec![("/productIdentifier/scheme".to_owned(), "missing".to_owned())],
        "a GTIN with no scheme states nothing about which scheme issued it"
    );
}
