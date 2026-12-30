# dpp-registry

[![crates.io](https://img.shields.io/crates/v/dpp-registry.svg)](https://crates.io/crates/dpp-registry)
[![docs.rs](https://img.shields.io/docsrs/dpp-registry)](https://docs.rs/dpp-registry)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

Interface types for the EU Digital Product Passport registry (ESPR Art. 13,
Implementing Regulation (EU) 2026/1778): registration payloads, the four persistent
identifiers, registration granularity, endpoints, responses, errors and transfer
notifications. Part of [dpp-core](https://github.com/odal-node/dpp-core) by
[Odal Node](https://odal-node.io).

No I/O, no HTTP client, no async runtime. Builds for `wasm32-unknown-unknown`. The
application provides the HTTP adapter that makes the calls, typically by implementing
`RegistrySyncPort` from `dpp-domain`.

## Status of the shapes

What the Official Journal fixes has been reconciled against it: registration
granularity and identifier linking, commodity codes, the operator-identifier scheme,
asynchronous validation. The Commission published the registry's OpenAPI documents on
18 December 2026, and the crate follows them in part:

- **Routes, headers and their limits** follow them. The `endpoint` module says for each
  one whether it is published or this crate's own.
- **The submission request** follows them: `SubmissionRequest` is the body of a
  registration and of a correction. `EuRegistryEnvelope` is not what the API takes.
- **Replies** follow them: `AcceptedOperation` for an accepted submission, then
  `RegistryTask` and `RegistryTaskItem` for its task, and `RegistrationDetails` for the
  registration record. A task whose status and result contradict each other has no result:
  `RegistryTask::succeeded` answers `None`, never success. `SubmissionReceipt` and
  `PassportResult` are not published bodies, and the replies of the product group routes are
  not modelled.
- **Authentication** is a bearer token. The Commission's *Service Account Technical
  Integration Guide* of the same day says how one is obtained: a service account signs a
  short-lived JWT with its own P-384 or P-521 key (`private_key_jwt`) and sends it to
  `RegistryEndpoint::token_endpoint`. The registry takes no shared secret. This crate gives
  the address, and signing and asking are the caller's part. A token proves nothing about
  the verified status of Art. 4, which needs a qualified electronic seal or a qualified
  electronic attestation of attributes.
- **Transfer of a registration** has no published route.

The item-by-item account, settled and open, is the EU Registry Readiness section of
[`docs/regulatory/COMPLIANCE.md`](../../docs/regulatory/COMPLIANCE.md).

## When to use this crate

- You implement `RegistrySyncPort` and need the request and response types.
- You model passport registration and transfer-notification payloads for the EU
  registry.
- You need a battery passport in the Commission's battery model.
  `semantic::project_battery` writes one document per access level, never fills in a value
  the passport does not state, and lists every element it leaves out with the reason.

## Example

Identifiers validate structurally before any network call, so a bad GTIN check digit
is caught here rather than by the EU endpoint:

```rust
use dpp_registry::ProductIdentifier;

let product = ProductIdentifier {
    scheme: "gtin".into(),
    value: "09506000134352".into(),
    label: Some("EcoCell 18650".into()),
};
assert!(product.validate().is_ok());

// Same GTIN with a corrupted check digit
let corrupted = ProductIdentifier {
    scheme: "gtin".into(),
    value: "09506000134353".into(),
    label: None,
};
assert!(corrupted.validate().is_err());
```

`RegistrationPayload` carries the four Annex III identifier classes (product, item,
facility and operator), and `RegistrationPayload::validate` checks them together
before a round-trip. A runnable version is in
[`examples/registry_identifiers.rs`](examples/registry_identifiers.rs).

## Relationship to other crates

| Crate | Role |
|---|---|
| `dpp-domain` | Provides `Passport`, `PassportId`, `DppError` and the `ProductIdentifier` this crate maps from; required |
| `dpp-rules` | Shared identifier syntax (GTIN check digits); required |

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
