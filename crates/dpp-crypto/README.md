# dpp-crypto

[![crates.io](https://img.shields.io/crates/v/dpp-crypto.svg)](https://crates.io/crates/dpp-crypto)
[![docs.rs](https://img.shields.io/docsrs/dpp-crypto)](https://docs.rs/dpp-crypto)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue.svg)](../../LICENSE)

Cryptographic primitives for EU Digital Product Passports: key management in which every
key carries its signature algorithm (Ed25519, or ECDSA as ES256, ES384 and ES512 on P-256,
P-384 and P-521), JWS signing and verification, COSE_Sign1 signing and verification,
JCS canonicalisation, JAdES-B-B, B-T, B-LT and B-LTA signature construction, and an
AES-256-GCM encrypted keystore with Argon2id key derivation and rotation. Part of
[dpp-core](https://github.com/odal-node/dpp-core) by [Odal Node](https://odal-node.io).

Pure Rust, with no I/O beyond the keystore file. It does not build for
`wasm32-unknown-unknown`, because the RNG needs a platform entropy source.

**This crate has no workspace dependencies.** Verifiable Credentials, `did:web`
documents and status lists are in [`dpp-vc`](../dpp-vc); the per-field disclosure
policy is `dpp_domain::access`. What remains here is primitives, and none of them needs
a domain type.

## When to use this crate

- You need to sign or verify passport data as a compact JWS or `COSE_Sign1`. Every key
  records its algorithm: Ed25519 (`EdDSA`), P-256 (`ES256`), P-384 (`ES384`) or P-521
  (`ES512`). JWS verification accepts compact and flattened JSON serialization.
- You need JCS canonicalisation, so two nodes produce byte-identical payloads before
  signing.
- You manage signing keys at rest (generation, rotation, revocation, archival) with
  encryption and integrity protection.
- You need to sign with a key someone else generated, given as its private JWK:
  `KeyEntry::from_private_jwk` builds it in memory, and it is never written to a store.
- You need to build an **ETSI TS 119 182-1 JAdES-B-B, B-T, B-LT or B-LTA** signature
  whose signature value comes from elsewhere, typically a remote signing service. The
  `jades` module derives the signing input and assembles compact B-B or flattened JWS JSON
  at higher levels. B-T obtains an RFC 3161 token through the caller's `TimestampAuthority`;
  B-LT adds caller-supplied certificate and revocation material; B-LTA obtains an archive
  token through `ArchiveTimestampAuthority`. Timestamp construction uses Base64url `etsiU`
  incorporation by default; callers can explicitly select clear-JSON incorporation with an
  RFC 8785-canonicalized imprint when their relying parties support the indicated
  canonicalization algorithm. The builder performs no I/O and does not decide whether
  evidence is complete or trusted.
- You need **selective disclosure** over a JSON payload: claim values replaced with
  salted hashes, so a holder can reveal a subset later. The `sd_jwt` module implements
  the mechanism of IETF RFC 9901. Which claims are sensitive is `dpp-domain`'s question,
  and credentials are `dpp-vc`'s.

## COSE_Sign1

The `cose` module signs and verifies attached-payload `COSE_Sign1` messages (RFC 9052)
with the same Ed25519 and ECDSA keys used by JWS. Signing takes a `KeyEntry`, payload,
caller-supplied byte-string `kid`, and optional protected `typ` and content type. The
verifier takes the expected `PublicKey`; it returns the verified payload and protected
header values, but does not resolve or trust the key. It accepts both tagged and untagged
messages and both polymorphic and RFC 9864 fully specified algorithm identifiers for the
key's algorithm; detached payloads are refused.

```rust
use dpp_crypto::cose::{CoseError, sign_sign1, verify_sign1};
use dpp_crypto::keystore::KeyEntry;

fn round_trip(key: &KeyEntry) -> Result<(), CoseError> {
    let payload = br#"{"product":"battery"}"#;
    let message = sign_sign1(
        key,
        payload,
        b"issuer-key-1",
        Some("application/vc"),
        Some("application/json"),
    )?;
    let verified = verify_sign1(&message, &key.public_key())?;
    assert_eq!(verified.payload, payload.to_vec());
    Ok(())
}
```

## JAdES construction

The `jades` module builds attached-payload signatures to ETSI TS 119 182-1 V1.2.1. It
prepares the protected header and JWS signing input, then accepts the raw signature
value from the signing key or service. It does not choose or invoke that signer.

| Baseline level | Construction | Serialization |
|---|---|---|
| B-B | Prepare the signing input and assemble the signature | Compact JWS by default |
| B-T | Add an RFC 3161 signature time-stamp through `TimestampAuthority` | Flattened JWS JSON |
| B-LT | Add caller-supplied certificate and revocation material with `JadesLongTermEvidence` | Flattened JWS JSON |
| B-LTA | Add an archive time-stamp through `ArchiveTimestampAuthority`; archive renewal appends a later token while preserving prior components | Flattened JWS JSON |

`TimestampAuthority` receives the base64url signature value; `ArchiveTimestampAuthority`
receives the archive imprint input. Their implementations belong to the application and
may perform network I/O. They must validate RFC 3161 responses and message imprints before
returning a token. The crate does not parse or validate certificates, select trust anchors,
check revocation status, or establish that supplied B-LT evidence is complete. DSS tests
recognize the expected baseline levels and detect selected corrupted timestamp inputs, but
self-signed fixtures do not establish trust, qualified status, or complete AdES validation.

## Example

```rust
use dpp_crypto::jws::{signer, verifier};
use dpp_crypto::keystore::KeyStore;
use serde_json::json;

fn sign_a_payload(store: &KeyStore) {
    let payload = json!({ "product": "battery", "status": "published" });
    // The kid travels in the JWS header, so a verifier can select the right key
    // from a DID document that may list several, including rotated ones. It is
    // the key's thumbprint URI here; a token verified through a DID document
    // carries the DID URL of the verification method that ends in it.
    let public = store.public_key("issuer").expect("the key exists");
    let kid = public.thumbprint_uri().expect("a valid public key");
    let jws = signer::sign(store, "issuer", &payload, &kid).expect("sign");

    assert_eq!(verifier::extract_kid_from_jws(&jws), Some(kid));
}
```

`KeyStore::open` **accepts a path where no file exists yet and creates the file there
on the first save**, so choose the path deliberately and keep it outside the source tree.
The directory has to exist. Opening also takes an exclusive lock on `<path>.lock`, beside
the store, and holds it until the `KeyStore` is dropped: a second `open` of the same file,
in this process or another, fails with `KeyStoreLocked` instead of risking a lost key, so
share one handle (an `Arc<KeyStore>`) and do not open the file twice.

Signing and publishing take a `&dyn KeyBackend`, so `KeyStore`, an encrypted file, is one
place keys can live and not the only one. A backend hands out a `KeyEntry`, which is one
key for as long as it lives, and rotation is the backend's own step. `MemoryKeyStore`,
behind the `test-utils` feature, is a second backend for tests.

A complete, runnable version including keystore
setup is in [`examples/sign_and_verify.rs`](examples/sign_and_verify.rs):

```bash
cargo run -p dpp-crypto --example sign_and_verify
```

## Signing with a key someone else generated

`KeyEntry::from_private_jwk` builds a signing key from the private JWK of a key someone
else generated. The key is held in memory and is never written to a store. The example
below takes the `secretKeyJwk` of a published test key: the P-256 key of the W3C
VC-JOSE-COSE suite, whose file is vendored with this crate. `sign` returns the raw
signature, which for P-256 is the 64-octet `R ‖ S`. It is not a compact JWS. It refuses
a revoked key with `KeyRevoked`; a key built from a JWK is not revoked.

```rust
use dpp_crypto::keystore::KeyEntry;
use serde_json::Value;

let text = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/src/jws/fixtures/w3c-vc-jose-cose/vm-p256.json"
));
let method: Value = serde_json::from_str(text).expect("a verification method");
let entry = KeyEntry::from_private_jwk(&method["secretKeyJwk"]).expect("a valid private JWK");

let message = b"a signed passport";
let signature = entry.sign(message).expect("a key built from a JWK is not revoked");
assert_eq!(signature.len(), 64);
assert!(entry.public_key().verify(message, &signature));
```

## Security notes

- The keystore uses Argon2id key derivation and HMAC-SHA256 integrity over the stored
  records. It has **not** been externally audited.
- `KeyStore::public_key` and `PublicKeyInfo` are public so the `did:web` builder in
  `dpp-vc` can read public key material and revocation state. Neither exposes private
  key material.
- Every key carries its algorithm. Ed25519 signs with `alg: "EdDSA"` and curve
  `Ed25519`, per RFC 8037. P-256 signs with `alg: "ES256"`, P-384 with `"ES384"` and
  P-521 with `"ES512"`, all with RFC 6979 deterministic nonces and low-S signatures,
  per RFC 7518 section 3.4.
- The `jades` module produces **structurally conformant** JAdES-B-B, B-T, B-LT and B-LTA
  signatures. The caller-provided `TimestampAuthority` and `ArchiveTimestampAuthority`
  are responsible for validating their RFC 3161 responses and matching message imprints;
  the caller selects and supplies B-LT validation values. None of these levels makes a
  signature *qualified*:
  under Regulation (EU) No 910/2014 a qualified signature needs a qualified certificate,
  a qualified creation device and the trust service provider behind them, none of which is
  a property of the assembled bytes. The module does not validate trust: AdES validation
  is ETSI EN 319 102-1 and needs trust anchors, certificate paths and revocation data.

## Relationship to other crates

| Crate | Role |
|---|---|
| none | This crate depends on no other workspace crate |
| `dpp-vc` | Depends on this crate for JWS, COSE, SD-JWT and key backends; holds credentials, `did:web` and status lists |
| `dpp-domain` | Holds `Audience`, `Disclosure` and the disclosure filter; no dependency in either direction |

## Minimum Rust version

1.100, enforced in CI.

## Licence

Apache-2.0. See [LICENSE](../../LICENSE).
