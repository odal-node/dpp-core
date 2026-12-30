# dpp-domain

[![crates.io](https://img.shields.io/crates/v/dpp-domain.svg)](https://crates.io/crates/dpp-domain)
[![docs.rs](https://img.shields.io/docsrs/dpp-domain)](https://docs.rs/dpp-domain)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

Domain types, port traits, versioned JSON Schemas and per-field disclosure policy for
EU Digital Product Passports. Part of [dpp-core](https://github.com/odal-node/dpp-core)
by [Odal Node](https://odal-node.io).

This is the foundational crate: other `dpp-*` crates may depend on it, and several do.
It holds what changes when EU regulation changes, and nothing else.

## When to use this crate

- You need the passport data model: `Passport`, `ProductGroupData`, `TransferChain`.
- You need to know **which law reaches a product group**. `InstrumentCatalog` holds one
  manifest per act, with a `PassportObligation` and one `InstrumentBinding` per (act,
  product group) pair. Obligations accumulate (ESPR Art. 5(7) lets acts overlap and sets
  no precedence between them), so the answer is a set, and a determination is always
  made under a named act.
- You are writing an adapter (a database, an HTTP layer) and need the port traits:
  `PassportRepository`, `IdentityPort`, `PluginHost` and the others.
- You want to validate passport data against the embedded JSON Schemas.

## Example

```rust
use dpp_domain::access::{ProductGroupAccessPolicy, filter_by_classes};
use dpp_domain::catalog::ProductGroupCatalog;
use dpp_domain::{CredentialRole, DisclosureSet, ProductGroup};
use serde_json::json;

// Product groups are data, not code: one embedded manifest each. The descriptor
// carries identity, scope, schema versions, disclosure and plugin binding, and no
// law at all. Status, legal basis, passport obligation, dates, retention and
// granularity are properties of an (act, product group) pair and live on
// `InstrumentBinding` in `InstrumentCatalog`.
let catalog = ProductGroupCatalog::new();
let battery = catalog.get("battery").expect("battery is in the catalog");
assert_eq!(battery.key, "battery");

// Disclosure classes come from the schema *version* a passport declares,
// not from one unversioned map. That is what lets a published passport keep
// the classification its signatures were taken under: reclassifying a field
// is a new schema version, and an older passport goes on being filtered by
// the version it was validated against.
let policy = ProductGroupAccessPolicy::for_schema_version("battery", &battery.current_schema_version)
    .expect("the current battery schema classifies every property");

// A passport: envelope fields, with the product group's own data nested under
// `productGroupData`. The nesting matters: a product group's schema classifies
// its own payload and has no authority over the envelope around it.
let full = json!({
    "productName": "EcoCell",
    "productGroupData": { "productGroup": "battery", "stateOfHealthPct": 87.5 }
});
let public = filter_by_classes(&full, &policy, DisclosureSet::PUBLIC);

// State of health is Annex XIII point 4: data about one individual battery. Its
// purchaser reads it. The public does not, and neither does a repairer.
assert_eq!(public.filtered_data["productName"], "EcoCell");
assert!(public.filtered_data["productGroupData"].get("stateOfHealthPct").is_none());

let purchaser = ProductGroup::Battery.classes_for(&CredentialRole::Purchaser);
let theirs = filter_by_classes(&full, &policy, purchaser);
assert_eq!(theirs.filtered_data["productGroupData"]["stateOfHealthPct"], 87.5);
```

To filter a bare product-group payload (a document already inside `productGroupData`,
which is how a two-pass caller handles the two halves separately), use
`filter_by_classes_in_scope` with `DocumentScope::ProductGroupData`. Filtering a
payload as an envelope applies none of the product group's classes, so every
restricted field in it would be served.

To make the view of a `Passport` that you sign and serve, use `redact_passport`. It
also takes out the signatures, the passport's own lints, and what its compliance result
would give away about a field the reader may not see.

## Relationship to other crates

| Crate | Role |
|---|---|
| `dpp-rules` | Regulatory rules and identifier syntax this crate applies; required |
| `dpp-crypto` | JWS signing and the keystore; no dependency in either direction |
| `dpp-vc` | Credentials, DIDs (`did:web`, `did:key`, `did:webvh`) and status lists; depends on this crate |
| `dpp-digital-link` | GS1 Digital Link parsing; depends on this crate |
| `dpp-aas` | AAS submodel mapping; depends on this crate |
| `dpp-registry` | EU registry types; depends on this crate |
| `dpp-plugin-traits` | Contract between a product group plugin and its host; standalone, no dependency on this crate |

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
