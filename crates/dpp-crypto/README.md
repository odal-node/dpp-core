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
policy is `dpp_domain::access`. What remains here signs and checks what was signed, and none of
it needs a domain type.

## When to use this crate

- You need to sign or verify passport data as a compact JWS or `COSE_Sign1`. Every key
  records its algorithm: Ed25519 (`EdDSA`), P-256 (`ES256`), P-384 (`ES384`) or P-521
  (`ES512`). `verify_jws` verifies compact JWS only; `verify_jws_with_payload` also accepts
  flattened JSON serialization and returns the payload bytes the signature covers, which
  is the only payload a caller may act on.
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
  incorporation by default, appending each encoded component unchanged to the archive
  imprint. Callers can select clear-JSON incorporation, which canonicalizes each component
  with RFC 8785. The builder performs no I/O and does not decide whether evidence is complete
  or trusted.
- You need to know what an RFC 3161 time-stamp token proves. `time_stamp::read_time_stamp_token`
  checks its signature, the purpose and validity of its certificate, and that it is for your
  bytes, and returns the time and the certificate. `judge` then says whether the time holds, with
  the trust anchors and the revocation data you give.
  The module is behind the `time-stamp` feature, which is off by default and brings `der`,
  `x509-cert`, `rsa` and `sha1`.
- You need **selective disclosure** over a JSON payload: claim values replaced with
  salted hashes, so a holder can reveal a subset later. The `sd_jwt` module implements
  the mechanism of IETF RFC 9901. Which claims are sensitive is `dpp-domain`'s question,
  and credentials are `dpp-vc`'s.

## JAdES construction

The `jades` module assembles attached-payload JAdES structures described by ETSI
TS 119 182-1 V1.2.1. It prepares the protected header and JWS signing input, then
accepts the raw signature value from the signing key or service. It does not choose
or invoke that signer.

| Baseline level | Construction | Serialization |
|---|---|---|
| B-B | Prepare the signing input and assemble the signature | Compact JWS by default |
| B-T | Add an RFC 3161 signature time-stamp through `TimestampAuthority` | Flattened JWS JSON |
| B-LT | Add caller-supplied certificate and revocation material with `JadesLongTermEvidence` | Flattened JWS JSON |
| B-LTA | Add an archive time-stamp through `ArchiveTimestampAuthority`; archive renewal appends a later token while preserving prior components | Flattened JWS JSON |

`TimestampAuthority` receives the base64url signature value; `ArchiveTimestampAuthority`
receives the base64url payload, protected-header and signature segments separated by
periods, then the ordered `etsiU` components with no additional separators. Base64url
components are appended unchanged; clear-JSON components are canonicalized individually
with RFC 8785. No external validator is known to check that input: DSS 6.2 does not
canonicalize, so Base64url incorporation is the default and the one DSS is checked against.
The tests recompute the clear-JSON input with a second RFC 8785 implementation.
Their implementations belong to the application and may perform network I/O. They must
validate RFC 3161 responses and message imprints before returning a token. The builders
refuse only bytes that cannot be a `TimeStampToken` at all (the whole `TimeStampResp`,
base64 text, a truncated or padded buffer); they do not parse the token.
Every step that reaches a time-stamping authority borrows the signature it extends, so a
failed request loses nothing and can be repeated.

A signature is usually taken from B-T to B-LT and B-LTA over days, and the stage it has
reached lives in memory. `JadesSignature::restore` reads a serialized B-T, B-LT or B-LTA
back into a value that accepts the next stage, and `restore_archived` does so for B-LTA
alone. Restoration checks structure and nothing else: it does not verify the signature or
the timestamp tokens, and the caller must do that before relying on the restored value.
It refuses what the next stage cannot be built on. A protected header that is not a
baseline signature's: no `alg` naming a digital signature (not `none`, an HMAC or an
encryption algorithm), none of the digest references to the signing certificate that Table 1
asks for (`x5t#S256`, `x5t#o`, `sigX5ts`; `x5c` alone is not one), or no claimed signing
time (`iat` as an integer, or a `sigT` at a zero UTC offset). A protected header with `x5t`,
which clause 5.1.6 forbids; with `adoTst`, whose validation data belongs at the beginning
of `etsiU` where `JadesLongTermEvidence` cannot put it; or with `sigD`, `crit` or `b64`
other than `true`, whose archive-imprint input this crate does not build. The reference
components Table 1 forbids at B-LT and B-LTA; a second `xVals`, `rVals`, `axVals` or
`arVals`; an evidence component (`xVals`, `rVals`, `axVals`, `arVals`, `anyValData`,
`tstVD`) that is not the non-empty array or object of base64 values Annex B gives it; a
`tstVD` that does not immediately follow its `sigTst` or `arcTst` (clause 5.3.6.1); a
`sigTst` or `arcTst` that is not a well-formed RFC 3161 container; a `canonAlg` that
contradicts the incorporation; and mixed incorporation. Building a B-T signature likewise
refuses a header that names the signing certificate only through `x5c`.

What Table 1 leaves to whoever supplies the material stays with them, and nothing here
checks it: that a `sigTst` was issued before the signing certificate expired or was revoked
(requirement d), that validation data for the time-stamps is present (j), and that every
certificate and status value needed to validate the signature, its counter-signatures and
earlier time-stamps is in the signature before an `arcTst` is added (m).

`jades` does not parse or validate certificates, select trust anchors, check revocation
status, or establish that supplied B-LT evidence is complete. DSS tests recognize expected
baseline levels, including renewed B-LTA, and reject selected corrupted timestamp inputs, but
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

`KeyStore::create` **makes a store and writes it at once**; it refuses a path where
anything already is, so it never replaces a store and the keys in it. `KeyStore::open`
and `KeyStore::open_and_migrate` **read a store that exists, and refuse a path with no
file** with `KeyStoreMissing`, so a mistyped path or a volume that is not mounted fails
at the open, and does not become a new, empty store the next `generate_key` fills. A file
that a later release wrote in a newer format is refused with `KeyStoreTooNew` and left as
it is. Choose
the path deliberately and keep it outside the source tree. The directory has to exist.
On Unix the file is written readable by its owner alone (`0600`).

Each of these takes an exclusive lock on `<path>.lock`, beside the store, and holds it
until the `KeyStore` is dropped: a second `open` of the same file, in this process or
another, fails with `KeyStoreLocked` instead of risking a lost key, so share one handle
(an `Arc<KeyStore>`) and do not open the file twice.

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
- The `jades` module assembles JAdES B-B, B-T, B-LT and B-LTA structures. The
  caller-provided `TimestampAuthority` and `ArchiveTimestampAuthority`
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
