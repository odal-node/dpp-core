# dpp-digital-link

[![crates.io](https://img.shields.io/crates/v/dpp-digital-link.svg)](https://crates.io/crates/dpp-digital-link)
[![docs.rs](https://img.shields.io/docsrs/dpp-digital-link)](https://docs.rs/dpp-digital-link)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

GS1 Digital Link URL parsing and building, and GS1 link-type content negotiation, for
EU Digital Product Passports. Part of [dpp-core](https://github.com/odal-node/dpp-core)
by [Odal Node](https://odal-node.io).

Pure Rust, no I/O, no network calls. Builds for `wasm32-unknown-unknown`.

AAS submodel mapping and the JSON-LD context used to live here and are now in
[`dpp-aas`](../dpp-aas) and [`dpp-vc`](../dpp-vc), so a consumer that wants a GS1 parser
does not compile an AAS mapper with it.

## When to use this crate

- You need to parse or build GS1 Digital Link URLs (GTIN, serial, batch).
- You resolve passport links and need to negotiate by link type, media type or
  what the caller may see.
- You need GS1 check-digit validation, or a QR-ready canonical URL for a passport.

## Example

```rust
use dpp_digital_link::{
    DigitalLink, DppMediaType, Gs1LinkType, LinkDescriptor, ResolutionRequest, negotiate,
};
use dpp_domain::{Disclosure, DisclosureSet};

// Parse a GS1 Digital Link URL
let link = DigitalLink::parse("https://id.gs1.org/01/09521234543213/21/ABC123").unwrap();
// `gtin()` is an Option: GS1 defines sixteen primary keys and a conformant
// link may open on any of them. Only the GTIN comes back validated.
assert_eq!(link.gtin().unwrap().as_str(), "09521234543213");
assert_eq!(link.serial(), Some("ABC123"));

// A link keyed on an SSCC parses too. Its value is held to GS1's dictionary
// for the AI (length, characters, check digit) but is not a typed identifier,
// and the only accessor for it says so.
let sscc = DigitalLink::parse("https://id.gs1.org/00/106141411234567897").unwrap();
assert_eq!(sscc.primary_key.ai(), "00");
assert!(sscc.gtin().is_none());
assert_eq!(
    sscc.primary_key.unvalidated_value(),
    Some("106141411234567897"),
);

// Negotiate the best link for a JSON consumer
let descriptors = vec![LinkDescriptor {
    link_type: Gs1LinkType::DigitalProductPassport,
    media_type: DppMediaType::Json,
    disclosure: Disclosure::Public,
    href: "https://api.odal-node.io/dpp/09521234543213/data".into(),
    title: Some("DPP JSON".into()),
    language: None,
}];

let request = ResolutionRequest {
    link_type: Some(Gs1LinkType::DigitalProductPassport),
    media_type: Some(DppMediaType::Json),
    classes: DisclosureSet::PUBLIC,
};

let best = negotiate(&descriptors, &request);
assert!(best.is_some());
```

A runnable version is in [`examples/parse_and_negotiate.rs`](examples/parse_and_negotiate.rs).

## Which revision of the URI syntax

The path grammar is read against **GS1 Digital Link URI Syntax 1.7.0**, section 4. The
register at [`docs/architecture/STANDARDS.md`](../../docs/architecture/STANDARDS.md)
records the revision, what was run against it and every deviation; the deviations are
also listed in this crate's API documentation.

EN 18219:2026 clause 6.3.2 names revision 1.6.0 for its identifier scheme 1. Whether a
1.7.0 claim carries over to that clause depends on how the two revisions differ, and is
not decided here.

## Scope

Syntax is not semantics. This crate proves that a link is well-formed GS1. It does not
prove that the GTIN is allocated to you, or that a resolver will find anything at the
other end. Nothing here supports the phrase "GS1-certified".

## Relationship to other crates

| Crate | Role |
|---|---|
| `dpp-domain` | Provides `Disclosure` and `DisclosureSet`; required |
| `dpp-rules` | Provides the GS1 character set check; required |
| `dpp-aas` | The AAS projection that used to live here; no dependency in either direction |

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
