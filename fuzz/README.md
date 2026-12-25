# dpp-core fuzz targets

libFuzzer targets for byte-level robustness checks. They need **nightly Rust on Linux**
(libFuzzer does not support Windows), so they run in the nightly CI job rather than in
`just check`.

## Targets

Each target exercises a boundary where untrusted bytes reach the library. The table names
the property it checks; parser targets must refuse malformed input without panicking.

| Target | Fuzzes | Where the bytes come from |
|---|---|---|
| `digital_link_parse` | Parse-build-parse fixed point for accepted GS1 Digital Link URIs | A scanned QR code |
| `plugin_contract` | `check_contract` on import and export names, and `SchemaVersionRange::contains` | The compiled file and the descriptor of a plugin |
| `jws_verify` | `verify_jws` and `extract_kid_from_jws` on compact tokens, against a key nobody can sign for, so a token that verifies is a failure too | A passport fetched from another operator, a proof file |
| `jws_malleability` | Mutated compact and flattened JWS tokens signed under fixture keys; accepted parts must match the signed seed | A signed token |
| `jades_restore` | Restore and restore-archived behavior for B-T, B-LT, and B-LTA signatures | A serialized signature |
| `vc_verify` | Credential, presentation, COSE, SD-JWT, snapshot, and status-token verification under keys with unavailable private halves; envelope decoding is gated by a verified presentation | Credential and status-token inputs |
| `signed_claims` | The same verifiers and the access-credential check, on claims the target signs with a fixture key, so the code after the signature runs; an accepted token must be in time and for this audience | An issuer with a genuine key and bad claims |
| `sd_jwt_presentation` | `sd_jwt_vc::verify` on a genuine SD-JWT whose Disclosures were dropped, repeated, swapped, rewritten or added to; it is refused, or shows exactly the issuer's claims the holder revealed | A holder's presentation |
| `public_view` | `redact_passport` and `filter_by_audience` on a rearranged passport of any product group and schema version; no audience is shown a value the schema keeps from it | A stored or fetched passport document |
| `ruleset_bundle` | `verify_bundle` under a signature check that answers as the input says; an accepted bundle was verified, is under the pinned algorithm, holds the content its manifest names, and is in effect | A ruleset bundle from outside: a header, a manifest and the content |
| `link_negotiation` | `ResolutionRequest::from_accept_header`, then `negotiate` over links the input picks; the media type is one the header names with the highest weight, and the link fits the type and the audience | An `Accept` header |
| `transfer_chain` | `TransferChain::from_value` against an independent reading of the same history, then initiating, completing, rejecting and cancelling; whatever is done, the chain is stored and read again | A stored transfer history |
| `aas_export` | `build_aas_environment` on a changed passport of any product group; the export is refused with a reason, or the published AAS schemas take it, each value has the text its type asks for, and no text the audience is not shown is in it | An operator's passport data, handed out as an AAS document |
| `registry_projection` | `project_battery` on a changed battery passport of each category the model covers; every element of every access level is stated or listed as left out, never both | An operator's battery data, on its way to the central registry |
| `registry_reply` | The registry's replies: words that are known, nearly known or anything, and whole replies as JSON; only a reply that says so and nothing else is a registration | The central registry's answers |
| `resolve_verification_key` | `resolve_verification_key` on a DID document and a compact token, then `verify_jws` under any key it resolves; the two are split at the first zero byte | A DID document and a token fetched from another operator |
| `cose_sign1_verify` | `verify_sign1` on `COSE_Sign1` bytes, against a key nobody can sign for, so a message that verifies is a failure too; its unknown header parameters carry any CBOR value, which the target reaches | A credential or presentation secured with COSE |
| `sd_jwt_parse` | `SdJwt::parse` and `Disclosure::parse` | A holder's selectively disclosed presentation |
| `status_list_decode` | `StatusList::from_encoded_list` and the 1 KiB bounded decoder (base64url, then gzip), plus `get` | A credential issuer's revocation list |
| `token_status_list_decode` | `TokenStatusList::from_encoded_within` (base64url, then zlib, at each width the draft allows and one it does not), `get` and `set`, and `StatusReference::from_claims` | A status issuer's list and a credential's `status` claim |
| `passport_from_stored` | `Passport::from_stored`, through the direct shape and the lens chain | A stored or fetched passport document |
| `identifier_parse` | The GTIN, GLN, commodity code, CN category, ICD, web URL, DID and calendar date parsers, and `ProductIdentifier` from JSON | Spreadsheet rows and API bodies |
| `schema_validate` | Any JSON against the newest schema of every product group | A create body |
| `element_string_parse` | `ElementString::parse` on scanner bytes, then `to_digital_link`, `build` and `DigitalLink::parse`: the GTIN, batch and serial must survive the round trip | A scanned GS1-128 or DataMatrix symbol |
| `did_web_url` | `did_web_document_url`, its URL read back by the `url` crate: HTTPS, a domain host, and the host, port and path the DID names | A DID a verifier is asked to resolve |
| `did_webvh_log` | `DidWebvhHistory::read` and its `resolve_verification_key`, on a DID, a token and a log split at the first two line breaks | A maker's signed history, fetched or copied into a file with a passport |
| `time_stamp_token` | `read_time_stamp_token` on DER bytes; for the certificates of the seeds, whose keys are not kept, no other time may come out | A time-stamp that comes with a signature or a file |
| `time_stamp_revocation` | `TimeStampStatement::judge` with the bytes as a CRL and as an OCSP response, on the token of a revoked service whose keys were discarded, so a token that holds is a failure | A revocation server, or a file with a signature |

Every `[[bin]]` in `Cargo.toml` is also listed in the matrix in
`.github/workflows/fuzz.yml`, which is the only place the targets run.
`crates/dpp-tests/tests/fuzz_targets_in_ci.rs` fails when the two lists differ.

## Run locally (Linux)

```bash
cargo install cargo-fuzz
cargo +nightly fuzz run digital_link_parse                          # until a crash or Ctrl-C
cargo +nightly fuzz run digital_link_parse -- -max_total_time=60   # 60-second smoke run
```

## Corpus and regressions

Each target has a small committed seed corpus under `seeds/<target>/`. The nightly job
copies these seeds into the target corpus, restores the matching corpus artifact from the
last successful run on the default branch when one exists, then minimizes and uploads the
result after the run. Artifacts are retained for 30 days and are uploaded only from the
default branch; a first run or an expired artifact starts from the committed seeds.

```bash
cargo +nightly fuzz run digital_link_parse -- -max_total_time=60
cargo +nightly fuzz coverage digital_link_parse
```

When cargo-fuzz finds a crash, it writes a reproducer to `artifacts/`. Minimise it
(`cargo +nightly fuzz cmin`, `tmin`) and commit the input as a named regression **unit
test** in the crate it broke, so the ordinary test suite keeps checking it.
