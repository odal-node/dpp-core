# Identity: DIDs, signing and key management

Identity spans two crates: the cryptographic primitives in `dpp-crypto` (key
management, JWS and COSE signing, and JAdES construction) and the trust layer in
`dpp-vc` (DID documents, Verifiable Credentials, status lists). This document
also covers the trust model that binds a physical product to its passport.

The split is deliberate: signing bytes is a different job from deciding whose signature
means what. `dpp-vc` depends on `dpp-crypto`, never the reverse.

---

## 1. What identity gives a passport

A passport without a cryptographic identity is an unverifiable claim. W3C Decentralized
Identifiers (DIDs) and Verifiable Credentials (VCs) provide three properties:

1. **Authenticity:** the data was issued by the named manufacturer.
2. **Integrity:** the data has not changed since it was issued.
3. **Binding:** the credential refers to the specific product being scanned.

The trust root is **DNS and HTTPS**, the same infrastructure that secures the
manufacturer's website. No blockchain is involved.

---

## 2. The `did:web` method

`did:web` is the simplest DID method for an organisation with its own web domain. The
DID document is a JSON file at a well-known HTTPS URL.

```text
did:web:manufacturer.example.com
    -> GET https://manufacturer.example.com/.well-known/did.json

did:web:manufacturer.example.com:path:subpath
    -> GET https://manufacturer.example.com/path/subpath/did.json

did:web:manufacturer.example.com%3A8443
    -> GET https://manufacturer.example.com:8443/.well-known/did.json
```

**Trust model:** if you trust that the manufacturer controls the domain (through DNS,
the HTTPS certificate and domain registration), you trust the public keys in its DID
document.

### From a DID to its URL

```rust
let url = dpp_vc::did_web_document_url("did:web:example.com%3A3000:user:alice")?;
assert_eq!(url, "https://example.com:3000/user/alice/did.json");
```

`did_web_document_url` is pure. It applies the resolution steps of the W3C Credentials
Community Group's *did:web Method Specification* (<https://w3c-ccg.github.io/did-method-web/>,
an unofficial draft, read on 2026-12-03): replace each `:` with `/`, percent-decode the
colon before a port, prepend `https://`, add `/.well-known` when there is no path, and
append `/did.json`. `did_for` makes the DID from a base URL, and for the host and port
forms the two are inverses. It returns a `DidWebUrlError` for a DID the method does not
allow:

| Refused | Variant |
|---|---|
| Not `did:web:` in lowercase | `NotDidWeb` |
| No host | `MissingHost` |
| A character outside letters, digits, `.`, `-`, `_`, `:` and `%`, so no DID URL (`/`, `?`, `#`), no `@`, no Unicode, no brackets | `DisallowedCharacter` |
| A `%` escape other than the colon before a port, or any in a path | `UnexpectedPercentEncoding` |
| A host that is not a domain name (empty or over-long label, a leading or trailing `-`, a name over 253 characters) | `InvalidHost` |
| An IP address, or a host a URL parser reads as one | `IpAddress` |
| A port that is not 1 to 65535 | `InvalidPort` |
| An empty path segment | `EmptyPathSegment` |
| A path segment `.` or `..` | `DotPathSegment` |

The specification says the identifier "MUST NOT include IP addresses", so the function
refuses an IP address whichever address it is. That includes `127.1`, `2130706433` and
`0x7f.0.0.1`, which a URL parser reads as IPv4 addresses. This is a rule about what a
`did:web` DID is, and it is not an access rule: a domain *name* can resolve to a loopback
or private address, only DNS can say, and this library does no DNS. That check belongs to
the fetch, below. `localhost` is such a name and passes the function.

The specification is silent on a `%` escape in a path, so the function refuses every one:
`%2F` or `%2e%2e` would let a DID read as one path and fetch another.

### The fetch contract

This library does not fetch. The application that does follows these rules. The
specification fixes rules 1 and 4. It says nothing about redirects, private addresses,
caching or a key the document no longer lists, so rules 2, 3, 5 and 6 are this
repository's.

1. **HTTPS only.** Fetch the URL `did_web_document_url` returned, with `GET`, and never
   at another scheme. A TLS failure is a failed fetch. The certificate must be valid
   for the host name in the DID, and the TLS settings follow the specification's in-transit
   security section, which this document does not restate.
2. **A redirect is a failed fetch.** Do not follow any 3xx response. A redirect can take
   the fetch to a host the DID does not name, and the `id` check in rule 4 cannot catch
   that: the other host can write any `id` it likes in the document it serves, so an open
   redirect on the DID's host would be enough to replace the DID's keys. An operator
   serves the document at the URL the DID gives.
3. **Refuse private and loopback addresses, after DNS resolution.** Resolve the host,
   then refuse the fetch if any returned address, IPv4 or IPv6, is one the IANA IPv4 and
   IPv6 special-purpose address registries mark as not globally reachable (read
   2026-12-03). Among them: loopback (`127.0.0.0/8`, `::1`), private use (`10.0.0.0/8`,
   `172.16.0.0/12`, `192.168.0.0/16`, `fc00::/7`), link local (`169.254.0.0/16`, which
   holds the address cloud hosts serve credentials from, and `fe80::/10`), shared address
   space (`100.64.0.0/10`), and the unspecified, benchmarking, documentation and reserved
   blocks. Also refuse multicast (`224.0.0.0/4`, `ff00::/8`). An address that carries an
   IPv4 address inside it is checked by the one inside: `::ffff:0:0/96`, the NAT64 prefix
   `64:ff9b::/96` and 6to4 `2002::/16`; refuse Teredo `2001::/32`. Then connect to an
   address from the set that was checked, and never to the result of a second lookup, which
   a hostile DNS server can answer differently. The certificate is still checked against
   the host name, not the address. A fetch through an HTTP proxy resolves at the proxy, so
   the proxy must enforce this rule, or the verifier must not use one.
4. **Check the document.** Only a 200 response is a document. Its `id` must equal, as text, the DID the fetch was made for
   (the specification's resolution step 7). `resolve_verification_key` then checks that
   the `kid` names that same `id`. Bound the size of the body and the time of the fetch.
5. **Cache for at most one hour, counted from the origin.** Send the request with
   `Cache-Control: no-cache`, so that a cache on the way checks with the origin server
   instead of answering from its own copy. Keep a document only after a fetch that passed
   every rule above, and only while its age is under 60 minutes. Its age is the response's
   current age as RFC 9111 §4.2.3 computes it from the `Age` and `Date` headers, not the
   time since this fetch, so a response a cache had already held for 50 minutes can be kept
   for 10 more. Keep it for less if the response says so (`Cache-Control: no-store`, or a
   freshness lifetime that ends sooner, RFC 9111 §4.2.1). A longer `max-age` does not extend
   it. A response whose age is already 60 minutes or more is a failed fetch. The bound is the
   longest a key can verify after the issuer has removed it from the document. When the time
   is up, fetch again; if that fails, verification fails, and the expired copy is not used
   instead. A failed fetch is never kept as an answer to which keys a DID has.
6. **A document that no longer lists the key is the answer.** A passport verifies against
   the document as it stands at the fetch. `resolve_verification_key` returns `None`
   for a key the document does not list, so the passport does not verify, and that is
   intended. Rotation keeps the old key in the document, so passports it signed keep
   verifying. A **revoked** key is never listed, so passports it signed stop. A signature
   made by a key that is later found compromised cannot be told from one a thief made
   after, and the library has no record of when a signature was made, so the document
   cannot vouch for what a revoked key signed. The verifier therefore does not fall back to
   the current key, to an older cached document, or to a copy it kept for the purpose, and
   it does not treat the missing key as an unavailable document. It reports the passport as
   not verified. To make such a passport verify again, the issuer publishes a new version of
   it, signed with a key the document lists.

### The other two methods

A passport signed under a `did:key` or a `did:webvh` DID is checked the same way: get the
keys the DID stands for, find the one the token names, verify. What differs is where the
keys come from, and what a good signature then says.

| | `did:web` | `did:key` | `did:webvh` |
|---|---|---|---|
| The DID is | an address | the key itself | a code and an address |
| The keys come from | a document at the address | the DID | a signed history at the address, or a copy of it |
| Needs a fetch | yes | no | no, if a copy is at hand |
| After a key change | the same DID | another DID | the same DID |
| After a move to another address | another DID | nothing to move | the same code |
| A new owner of the address | speaks for the maker | nothing to take over | cannot continue the history |
| A stolen key can be withdrawn | yes | no | yes |

```rust
// did:key: no fetch.
let document = dpp_vc::did_key_document(did).ok_or("not a did:key this library reads")?;
let key = resolve_verification_key(&document, jws);

// did:webvh: fetch the log, or take the copy that came with the passport.
let url = dpp_vc::did_webvh_log_url(did)?;
let history = dpp_vc::DidWebvhHistory::read(did, &log, now)?;
let key = history.resolve_verification_key(jws);
```

**Neither says who the maker is.** Anybody makes a `did:key` in a moment, and anybody starts
a `did:webvh` history that names any address in its first entry. A verifier shows the DID or
the address it confirmed, never "the manufacturer", unless something else ties the two. For a
`did:webvh` that is the address the log was fetched from, and not an earlier one that the log or
the token names.

The fetch contract above holds for a `did:webvh` log too, with these differences:

- The URL is the one `did_webvh_log_url` returns, and the file is `did.jsonl`.
- `DidWebvhHistory::read` takes the place of the `id` check in rule 4. It checks every entry:
  its hash and its place, its time, that a key signed it that was allowed to, and that its
  document belongs to the same code.
- **A log is an answer as of its last entry, fetched or copied.** A log whose newest entries
  are cut off is still valid. Whoever supplies a copy can supply one from before a key was
  withdrawn, and so can an address that was restored from a backup, or that the maker no
  longer holds. Rule 5 bounds the age of the response and not of the log in it. So the verifier
  states the date of the last entry, and keeps, for each code, the `versionId` of the newest
  entry it has accepted. A log without that entry is an older one, and a failed fetch. A
  verifier that has never seen the newer entry cannot tell, and nothing in the log tells it,
  unless the log is finished: then it cannot have been cut off.
- **A deactivated DID is an answer, and not a failed fetch.** The verifier keeps the entry that
  says so as the newest one, like any other, and reports the passport as not verified.
- **Rule 2 has one exception: a DID that has moved.** The rule is there because another host can
  write any `id`. It cannot write this history, whose code is the hash of its first entry and
  whose changes are signed, and the specification prefers a redirect from the old address to the
  new one. A verifier may follow one redirect, with rules 1 and 3 applied to the new URL, and use the
  log it finds only if `read` accepts it for the DID that was asked for, and the URL is the one
  `did_webvh_log_url` gives for the DID of its last entry, `history.versions().last()`. An older
  log, served from somewhere else, fails the second check. `current()` is not for this: it is
  `None` once the DID is deactivated.
- **When the old address is gone, only a copy says where the maker is now.** A passport names the
  address it was signed under. The last entry of a copy names a later one, and the verifier
  fetches there. Without the old address and without a copy, a passport signed before the move
  can no longer be verified. A maker who moves therefore lets the log travel with the passport,
  and keeps the old address, with the whole log or a redirect, for the passports that went out
  without it.

`DidWebvhHistory::resolve_verification_key` looks a key up in the newest version, as rule 6
asks. A DID that moved keeps its code, so a passport signed under the old address finds its
key in the document of the new one.

#### A log with witnesses

A log can name witnesses: others who approve each change, so that the maker alone cannot
rewrite it. Their proofs are in a second file beside the log. `DidWebvhHistory::read` refuses
such a log with `LogEntryError::Witnesses`, which says that only the proofs are missing. The
verifier then fetches the file, under the same contract, and reads both:

```rust
let proofs = dpp_vc::did_webvh_witness_url(did)?; // fetch this
let history = dpp_vc::DidWebvhHistory::read_witnessed(did, &log, &witness_file, now)?;
```

- **Fetch the log first, and then the proofs.** The maker publishes them in the other order. A
  change between the two fetches can still leave a log without its proofs, so on
  `LogEntryError::Unwitnessed` fetch both once more before reporting the passport as not verified.
- **A copy needs both files.** A log that travels with a passport takes its witness file along.
- **The maker chooses the witnesses.** The log names them by their keys, and the maker can hold
  those keys too. So a log that reads well keeps its own rule, and says no more about who
  watched it.

### Writing a `did:webvh` log

`DidWebvhLog` starts a log and adds the changes a maker needs: a new or a withdrawn passport
key, a new address, and the end. It returns text, and does no I/O.

```rust
let keys = DidWebvhChangeKeys { signer: &first, next: &[drawer.public_key(), bank.public_key()] };
let mut log = DidWebvhLog::start("example.com", &store, "maker", &keys, now)?;
// Later: a key was stolen. The store has revoked it and made another.
let keys = DidWebvhChangeKeys { signer: &drawer, next: &[new_drawer.public_key(), bank.public_key()] };
log.update_keys(&store, "maker", &keys, later)?;
```

Two kinds of key are kept apart, and `DidWebvhLog` refuses one key in both places:

| | Passport keys | Change keys |
|---|---|---|
| Sign | passports | entries of the log |
| Are | in the `KeyBackend`, on a machine that is connected | somewhere safe, until they are needed |
| Are used | every day | once each |
| Of what kind | any the library signs with | Ed25519, which the method requires |
| If one is stolen | revoke it, or `withdraw` it if its computer is gone, and publish the entry | the thief can take over the DID |
| If all are lost | make new ones and publish the entry; earlier passports keep verifying | the DID can never change again; passports keep verifying |

**The keys for the next change are always announced**, by their hash, in the entry before. So a
thief on the machine that signs passports cannot touch the DID. Any one of the announced keys
is enough, so announce two and keep them in different places. A key that was announced and has not
signed an entry can be announced again. One that has signed an entry cannot, and no key is ever both
a passport key and a change key. The end is the one exception to the announcing: `finish` first
stops it, and the same key then signs the last entry.

**A passport key that is listed stays listed until it is withdrawn**, because every passport it
signed stops verifying then. The `KeyBackend` withdraws a key by revoking it. A key that the backend
has no record of stays: a maker whose computer broke goes on with a new backend, and every passport
from the old one keeps verifying. `withdraw` names a key that the backend cannot revoke: one from a
computer that was stolen, one that a lost backend had revoked before that was published, or an older
key, since a backend revokes only its current one. A key that was withdrawn does not come back: a
backend restored from an old copy, which still signs with it, is an error until it is revoked there
too.

Read the document before you publish it, to see that the key you meant is gone. A backend revokes
the key that is current at that moment, so if a routine rotation came just before, it revokes the
newer one, and the other has to be named in `withdraw`. A `KeyEntry` of an older key also goes on
signing after `withdraw`, and what it signs does not verify: load the current key again wherever
passports are signed.

**Only a log that this library wrote is changed.** `DidWebvhLog::open` refuses any other, although
`DidWebvhHistory::read` reads it. Another program can say more about a key than is said here, use
one key for two things or twice, or list a withdrawn key again, and none of the assurances above holds for its log.

**Every entry is read back before it is kept**, by the same check a verifier makes. An entry that
breaks a rule is an error, and the log stays as it was. Each entry is dated at least one second after
the one before, so after quick changes the last one can be a few seconds ahead of the clock. The caller
publishes it when that time has come, because a verifier may refuse it until then.

**The caller stores the log before it publishes it**, and never loses it: an entry cannot be
written a second time, because two different entries with one number are two histories. The keys
for the next change are made and stored before the entry that announces them.

**Before each change the caller fetches the log it published and compares it with the stored one.** If
the published one goes on where the stored one ends, the stored one is an old copy, and the caller goes
on from the published one. The library cannot see this: an old copy is a whole and valid log. If the
key backend comes from the same old copy, it signs with a key that was withdrawn since, and after the
next change every new reader accepts that key again.

**The caller checks its clock as well.** Readers allow a few minutes at most (`dpp-vc` allows five). An
entry dated further ahead makes them refuse the whole log, and with it every passport of the maker,
until its time has nearly come. The way back is the log as it was before the change: the caller makes the
change again on that one, with the same change key. Taking the last entry off is not enough after
`finish`, which adds two. So the caller keeps the older log and that key until the published log has been
read back.

**`finish` ends a log, and every passport signed by a key it still lists keeps verifying.** After it no
key may sign an entry, so a copy of that log cannot have been cut off
(`DidWebvhHistory::is_finished`). It does not rule out a second log: whoever stole an announced
change key can write another entry after an earlier one, and finish that. A verifier that has seen the
right one tells them apart by the entry it kept. A passport key that is stolen after the end cannot
be withdrawn either, so the maker destroys those keys before publishing it. The caller keeps the
log as it was before until the finished one is published: if a key has to be revoked in between, it
throws the finished one away and finishes the other. The method's
`deactivated` takes the document away, and with it every passport the maker ever signed, so it is
read and not offered.

---

## 3. DID document structure

Every issuer has one DID document. `dpp_vc::did_builder` builds it from the
`dpp-crypto` key-backend state. This example uses Ed25519; the builder also publishes
P-256, P-384 and P-521 keys with their corresponding JWK and JOSE algorithm values.

```json
{
  "@context": ["https://www.w3.org/ns/did/v1", "https://www.w3.org/ns/cid/v1"],
  "id": "did:web:manufacturer.example.com",
  "verificationMethod": [
    {
      "id": "did:web:manufacturer.example.com#urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}",
      "type": "JsonWebKey",
      "controller": "did:web:manufacturer.example.com",
      "publicKeyJwk": {
        "kty": "OKP",
        "crv": "Ed25519",
        "x": "{base64url-public-key}",
        "kid": "urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}",
        "alg": "EdDSA"
      }
    }
  ],
  "assertionMethod": ["did:web:manufacturer.example.com#urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}"],
  "authentication": ["did:web:manufacturer.example.com#urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}"]
}
```

- `verificationMethod`: the current key first, then every archived key that has not been
  revoked, so earlier signatures remain verifiable. A **revoked** key is removed, the
  current one included, so its signatures stop verifying.
- `assertionMethod`: every listed key. This is the relationship a signature is checked
  against.
- `authentication`: the current key only, and left out when the current key is revoked.
  DID Core 1.0 §5.3.1 and §5.3.2 allow neither `authentication` nor `assertionMethod` to
  be empty, so a property with no key to list is left out, and so is `verificationMethod`.
- Each method is a `JsonWebKey` (W3C Controlled Identifiers v1.0) whose JWK carries its
  own `kid` and the `alg` the key signs under.

---

## 4. Key management (`dpp-crypto`)

### KeyStore

Ed25519 and ECDSA P-256, P-384 and P-521 key storage encrypted with AES-256-GCM,
persisted as a JSON file on the local filesystem. `generate_key` makes the default
Ed25519 key; use `generate_key_with` to choose another supported algorithm. The path is
injected, so tests use temporary directories.

```rust
let store = KeyStore::create(&path, passphrase)?; // a new store, written at once
store.generate_key(&key_id)?;             // new Ed25519 key pair
drop(store);
let store = KeyStore::open(&path, passphrase)?;   // a store that exists
let key = store.load_key(&key_id)?;       // load an existing key
```

`create` refuses a path where anything already is, so it cannot replace a store and its
keys. `open` and `open_and_migrate` refuse a path with no file as `KeyStoreMissing`: a
mistyped path, or a volume that is not mounted, fails at the open instead of becoming an
empty store that the next `generate_key` fills with a new identity. On Unix every save
writes the file readable by its owner alone (`0600`).

Both also refuse a file of a later format than the build writes, as `KeyStoreTooNew`, and
leave it as it is. That is what a host meets that goes back to an earlier release after a
later one upgraded the file, and it is not reported as tampering.

A store has one handle at a time. `open` takes an exclusive lock on `<store file>.lock`
and holds it until the handle is dropped, or the process ends; a second `open` of the file,
here or in another process, is refused at once with `KeyStoreLocked`, and the caller retries
if it means to wait. The lock is on a sibling file because each write renames a temp file
over the store. A build older than the lock takes none, so never run one against a file a
newer build has open.

### Key backends

Everything that signs, verifies or publishes a key takes a `&dyn KeyBackend`, not a
`KeyStore`. The encrypted file is one backend, and a device or a service that signs
without the key leaving it can be another. The trait holds what those callers use:
`load_key`, `public_key`, `archived_public_keys`, `list`, `generate_key_with` and
`rotate`. It assumes no key or signature size: the algorithm comes from the key.

`load_key` returns a `KeyEntry`, which signs and reports its own public key, and which is
one key for as long as it lives. The trait has no `sign(key_id, message)`. A caller that
read the public key and then signed by id could be handed a different key by a rotation
in between, and the token would carry the old key's `kid` and the new key's signature.
A key that is not held in memory is a `KeySigner`, and `KeyEntry::from_signer` makes an
entry over it.

Rotation is the backend's. Archiving the old key and installing the new one is one write,
so a crash leaves the old state or the new one, and a compromise revokes every copy of the
key in that write. How a backend is opened, and the file store's lock, integrity tag and
upgrade path ([KEY-STORE.md](KEY-STORE.md)), are not part of the trait. `MemoryKeyStore`, behind the `test-utils`
feature, is a second backend, and the signing, rotation and DID-document tests run
against it as well as the file.

### Key identifiers

A key is identified by its RFC 7638 SHA-256 thumbprint, written as an RFC 9278 URI:
`urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}`. The verification method's
id is the DID, `#`, and that URI. The identifier is derived from the key alone, so it
never changes: not when a newer key is generated, and not when another key is revoked
and drops out of the document. A position in a list could not promise that, and a signed
token's `kid` is fixed for as long as the token exists.

### Key rotation

Rotation does not invalidate existing signatures:

1. The current key is archived with a timestamp.
2. A new key pair is generated and listed first as the current key; it may use a
   different supported algorithm from the archived key.
3. Archived keys keep their identifiers and stay under `assertionMethod`.
4. Everything signed from now on uses the new key.
5. A token names the key that signed it in its `kid`, so verifiers use that key, not the
   current one.

---

## 5. JWS signing (`dpp-crypto`)

### Signing

`dpp_crypto::jws::signer::sign()` produces a compact JWS using the algorithm recorded
with the signing key: EdDSA with Ed25519, ES256 with P-256, ES384 with P-384, or ES512
with P-521.

1. Serialise the payload as RFC 8785 (JCS) canonical JSON.
2. Build the protected header: `{"alg": "<key algorithm>", "kid": "{kid}"}`, plus `typ`
   where the token type defines one. For anything verified through the DID document, the
   `kid` is the absolute DID URL of the signing key's verification method,
   `{did}#urn:ietf:params:oauth:jwk-thumbprint:sha-256:{thumbprint}`. An SD-JWT VC
   carries the thumbprint URI alone, which is what its issuer metadata's key set names.
3. Signing input: `base64url(header) || "." || base64url(payload)`.
4. Sign with the algorithm bound to the key.
5. Compact serialisation: `{header_b64}.{payload_b64}.{signature_b64}`.

A revoked key signs nothing. `KeyEntry::sign`, which every signature passes through, a
JWS, a `COSE_Sign1` and an SD-JWT Key Binding JWT alike, refuses it with `KeyRevoked`,
which names `KeyStore::revoke_and_rotate` as the way to a key that signs.

A `KeyEntry` a `KeyStore` hands out signs only while the store still publishes its key. The
store shares each key's state with every entry it has handed out for that key, `load_key`,
`load_archived_keys`, `generate_key` and the rotations alike, whether the entry was made
before a change or after. `sign` reads one atomic flag: it does no I/O and asks no backend.
There are four outcomes:

| The store's state for the key | `sign` |
|---|---|
| The key is current, or archived and not revoked | Signs. |
| The key is revoked, once `revoke_and_rotate` has returned | `KeyRevoked`, at the entry's next `sign`. |
| `generate_key` replaced the key, and no archive of it is left | `KeyRemoved`. |
| The store was dropped while the key could still sign | `KeyStoreClosed`. A key it had revoked or replaced before the drop keeps refusing with `KeyRevoked` or `KeyRemoved`. |

A hygiene `rotate_key` or an `archive_key` keeps the key published as an archived key that is
not revoked, so an entry loaded before it keeps signing: its tokens still verify, and a
rotation that lands between a caller's load and its sign does not fail the signature. A
signature already under way when a change commits may finish. A revocation whose save fails
changes nothing, because the file still has the key unrevoked, and so does every entry.
`KeyEntry::is_revoked` reports the revoked state.

The store's lock is what keeps every other handle from revoking its keys. An entry whose store
has been dropped has lost that, so a process that needs the key opens the store and loads it
again. An entry of a key that was revoked before the store was dropped still refuses as
revoked. An entry from `KeyEntry::from_private_jwk` belongs to no store and is not affected by
any store. A backend that keeps its keys behind a `KeySigner` builds its entries with
`KeyEntry::from_signer`, which carries the backend's flag as given, and refuses a revoked or
replaced key where the key is kept.

`EdDSA` is the identifier RFC 9864 deprecates in favour of `Ed25519`. It is still the one
written, because the European Commission's DSS validator maps only `EdDSA` for JOSE and
the W3C VC-JOSE-COSE test suite signs with it. Verification accepts both.

COSE is the same, for all four key algorithms: `COSE_Sign1` writes the polymorphic `alg`
(`-8`, `-7`, `-35`, `-36`) and verification also accepts the fully specified one RFC 9864
registers for the same key (`-19`, `-9`, `-51`, `-52`). A value that belongs to another key
is refused, as it was before.

### Verification

`dpp_crypto::jws::verifier` is the single place JWS verification lives:

```rust
let key = resolve_verification_key(&did_document, jws_compact)
    .ok_or("no verification method in the DID document fits this token")?;
verify_jws(jws_compact, &key)?;
```

The verifier:

1. Takes the issuer's DID document as an argument. This library does no network I/O, so
   your application fetches it first, under the fetch contract in §2.
2. Resolves the verification method the JWS `kid` names, with the binding checks of
   Controlled Identifiers v1.0 §3.3: the document is the one the `kid` names, the method
   belongs to that document, and `assertionMethod` references it. A `kid` that is a
   thumbprint URI must be the key's own, and a JWK that declares an `alg` must match the
   header. A token without a `kid` is refused.
3. Rebuilds the signing input and verifies the signature with the resolved key's
   algorithm. `verify_jws` verifies a compact JWS and refuses a flattened JWS JSON
   Serialization, whose text carries members the signature does not cover;
   `verify_jws_with_payload` accepts both and returns the payload bytes the signature covers,
   which is what a caller must read the claims from.

### JAdES baseline construction (`dpp-crypto`)

JAdES is a separate signature-format API, not a change to `IdentityPort` or the compact
passport JWS described above. `dpp_crypto::jades` prepares the protected header and
signing input for an external signer, then assembles attached-payload signatures:

- **B-B** assembles the signature as compact JWS.
- **B-T** adds an RFC 3161 signature time-stamp through `TimestampAuthority` and uses
  flattened JWS JSON Serialization.
- **B-LT** adds caller-supplied certificate and revocation material, including timestamp
  validation data where supplied.
- **B-LTA** adds an archive time-stamp through `ArchiveTimestampAuthority`; archive
  renewal appends a later timestamp without rewriting earlier protected components.

The timestamp-authority traits are I/O-free ports; an application provides their
implementations and validates the RFC 3161 responses and imprints. The builder assembles
the supplied validation values but does not establish evidence completeness, certificate
trust, or qualified-signature status. See the [`dpp-crypto` guide](../../crates/dpp-crypto/README.md)
for the construction boundaries and DSS test scope.

---

## 6. The QR code as trust anchor

The carrier (QR or Data Matrix) on a physical product encodes the product's digital link.
For a product identified by a GTIN, that is a **GS1 Digital Link** URI, not a proprietary
path. A product identified by an identification link or a DID has no GTIN to build one
from: `build_qr_url` returns `None` for it, and the caller chooses the carrier.

```text
{resolver_base}/01/{gtin}                        model level
{resolver_base}/01/{gtin}/10/{batch}             batch level
{resolver_base}/01/{gtin}/21/{carrier serial}    item level, or no level stated
```

- `resolver_base` is deployment configuration. An operator sets it to their **own
  domain**, so the printed label carries the same trust root as their `did:web`
  identity.
- The GTIN and identifier come from the passport's own fields, never from a stored
  `qrCodeUrl` value. Before you print a label for a published passport, check its JWS. The
  first label is built before signing, because `qrCodeUrl` is part of what is signed.
- What follows the GTIN is `Passport::carrier_qualifier`, chosen by the passport's
  `granularity`. A GTIN with AI 21 is a serialised GTIN, which GS1 defines as identifying
  **one individual** item, so a model-level or batch-level carrier, printed on every unit
  it covers, carries no serial. Regulation (EU) 2024/1781 Art. 10(1)(f) draws the same
  line: the data *"shall refer to the product model, batch or item"*. A passport that
  states no level prints a serial, as every carrier did before the level was read. A label
  resolves back to its passport through `PassportRepository::find_by_carrier`, which
  compares the same value; a serial label resolves at any level, so labels printed before
  a passport stated its level keep working.
- The `/21/` segment is the passport's **carrier serial**,
  `Passport::effective_carrier_serial`: the serial the operator attributes (the act Art.
  77(3) of Regulation (EU) 2023/1542 names) or, when it attributes none, twenty hex
  characters from the random tail of the passport id. Either way it is one to twenty GS1
  CSET 82 characters.
- The `/10/` segment is printed only at batch level, where the lot is what the carrier
  identifies, and `Passport::validate` then holds `batch_id` to GS1 AI 10's one to twenty
  CSET 82 characters. Below batch level the serial alone resolves the label, and the lot
  stays operator free text that no carrier prints.

`build_qr_url` does **not** verify the passport: verify it before you build its carrier.
If the product group data has no GTIN (an unmodelled product group, for example), the builder
returns `Ok(None)`, because there is no GS1 Digital Link to print. Because the carrier is standard GS1 Digital
Link, any conformant resolver serving the same path answers the same scan, so moving a
passport is a DNS or registry change, not a reprint.

---

## 7. Moving to EBSI later

EBSI (`did:ebsi`) is the EU's own DID infrastructure for regulated credentials. This
library does not support it yet. An issuer can move to it later without re-issuing
existing passports:

1. Register the issuer on EBSI, which creates a `did:ebsi` DID.
2. List the EBSI DID in the `did:web` document's `alsoKnownAs` property, the DID Core
   property for another identifier of the same subject. The `did:web` builder in
   `dpp-vc` does not write that property, so the issuer adds it.
3. Issue new passports with `did:ebsi` as the issuer.
4. Old passports keep `did:web` and remain verifiable through it.
5. Both DIDs are valid during the transition.

No passport is invalidated and no QR code needs reprinting.
