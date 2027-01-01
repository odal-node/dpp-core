# Persisted shapes: changing a struct that is already on disk

**Status:** standard. Governs `Passport` and every `ProductGroupData` variant.
**Enforced by:** `crates/dpp-domain/tests/schema_compat.rs`, for one of the two halves
below. The other half has no automated check; §6 says so.

Most breaking changes in this workspace are free. Nothing is 1.0, the versioning policy
says a minor bump may break, and a consumer that stops compiling has been told. This rule
exists because two of the types do not work that way.

---

## 1. Why these types are different

`Passport` and the `ProductGroupData` variants are the literal on-disk shape of every
passport ever stored. A non-additive change to one of them does not break a consumer at
compile time. The moment a deployment upgrades its `dpp-domain` version, it either makes
already-written documents of that shape fail to deserialise or, where serde ignores or
defaults the old field, silently drops their data: a **runtime failure against data,
discovered per request, with no compile-time signal**.

This has happened, and the cost is recorded:

- `TextileData.gtin` became required and `countryOfManufacturing` was renamed to
  `countryOfOrigin`. Downstream, that broke reads for **244 of 276 stored passports** on
  upgrade.
- `sector` to `productGroup` and `sectorData` to `productGroupData` renamed envelope keys.
  `product_group` is required, so every document written before the rename stopped
  deserialising, and the list endpoint returned 500 for any page containing one.

Both changes were correct. The failure was making them the way an ordinary breaking
change is made.

**So the usual reasoning does not transfer.** "Pre-1.0 breaking changes are free" is a
statement about *consumers who compile against us*. It says nothing about documents
already written, which do not recompile.

---

## 2. What is covered, and the split that matters

Two halves, with **different rules and different enforcement**. Conflating them is the
mistake this section exists to prevent.

| | Envelope | `productGroupData` |
|---|---|---|
| What | every field on `Passport` outside `product_group_data` | the per-product-group sub-object |
| Versioned? | **no**: there is no envelope schema version | yes, by `schema_version` |
| Lens escape hatch? | **never** | yes |
| Frozen-fixture coverage? | **none** (§6) | one per declared version |

`schema_version` applies to `product_group_data` **only**. There is no envelope version,
and none is planned.

**The envelope is never lensed, on purpose.** A lens transforms one product group's
sub-object. An envelope field is shared by every product group's stored documents, so a
faulty envelope transform would corrupt all of them at once. `Passport::from_stored` says
so at the method and `Passport::schema_version` at the field.

The consequence people get wrong: **the envelope has no escape hatch, so for the envelope,
"additive only" is the entire protection.**

**A field's type decides what a read refuses.** A type that is valid by construction and
valid on read, such as `CommodityCode`, refuses on read whatever it refuses to build. In an
envelope field that would make a stored document unreadable, per request, after an upgrade,
if it holds a value that was accepted before, and a fetched one unreadable for good. So an
envelope field that holds a value another type validates holds the *declared* form of it,
which keeps any string as written and answers validity separately:
`Passport::commodity_code` is a `DeclaredCommodityCode`. It writes the same JSON a
`CommodityCode` does, so the wire is unchanged.

---

## 3. What additive means

A change is additive when a document written before it still deserialises after it,
unchanged.

**Allowed:**

- A new field that is `Option<T>` with `#[serde(default)]`, or has a `#[serde(default)]`
  producing a meaningful value.
- A new enum variant on a type that only we ever *write*.
- A rename **that keeps accepting the old key**, through `#[serde(alias = "...")]` or a
  hand-written `Deserialize`.

**Not additive:**

- Making an existing optional field required.
- Renaming a key without keeping the old one readable.
- Changing a field's type, including the element type of a collection.
- Removing a field that a document may carry. §6 explains why this one is especially
  quiet.

`#[serde(default)]` protects a key that is **absent**. It does nothing for a key that is
*present* in a shape the type no longer accepts, which is why a changed element type fails
where an added field does not.

**Worked example:** `ComplianceResult::input_hash` (`inputHash`) is an `Option` with
`#[serde(default)]` and `skip_serializing_if`. A determination written before it reads
with `None`, and a build older than it ignores the key, since `ComplianceResult` does not
deny unknown fields. The key is written only on a determination attached after the change,
so nothing already signed changes bytes. The change is in behaviour, not shape: a draft
carrying an unbound determination is refused at first publish.

On a fetched passport the key is read the same way. A public view signed before 0.26.0 carries
it, and one signed since does not: the hash covers the hidden fields too, and a guess about one
could be checked against it. A fetched passport without the key reads with `None`; one with it
reads a plain string that an older build ignores. Neither is grounds to refuse a fetched
document. Nobody can take the key out of a view that is already signed, so
`filter_by_classes` leaves such a view as it is.

**Worked example: a plain text that gains a language.** `usableExtinguishingAgent` was stored
as a plain string. The Commission's model keys that text by language, and a language map is a
different type, so the key could not change type: a build that knows only the string refuses a
map, and a fetched passport cannot be rewritten. The map went under a new key,
`extinguishingAgent`, and the string stayed as it was, never given a language. The same shape
holds for the two reference tests and the negative events. A key added in the same unreleased
schema version, such as the ten waste items, is the exception that proves the rule: no stored
document holds it yet, so it takes the language-keyed type directly. `LocalizedText` is valid by
construction and on read, so a stored map that could not have been built cannot be read.

**A code list read against stored data only grows.** A language tag is checked against the ISO
639-1 and ISO 3166-1 tables each time a passport is read. Removing a code from either table is
therefore a non-additive change, even when the standard has withdrawn it: a battery passport that
names it would no longer read as typed data, and a signed one cannot be rewritten. Add new codes,
and keep the old ones. A rule that uses a list the other way round, to refuse a text that should
have been a code, belongs in the checks before a write and not in the read: a code added later
could match a text in a passport that is already signed. A battery's chemistry is checked that way.

**Worked example: a value that takes another form.** Battery schema v3.0.0 made
`batteryChemistry` a list of codes, `["lithiumIonLFP"]`, where it was one text, `"LFP"`. That is not
additive, so it came with a new major version. Reading the old form was not enough. A view is
built from the typed passport, and its signature covers the letters `LFP`, so the type also
remembers the form it was read in and writes that one back. The codes that took the place of other
words, `reused` for `re-used`, do the same through `AsWritten`. The same version stopped writing
`stateOfHealthPct`, which a battery without the figure had always written as `null`. The signature
covers the `null` too, so the type tells it from an absent key.

---

## 4. The escape hatch, and its exact reach

A non-additive change to `product_group_data` is allowed when it ships with:

1. a new schema version under `crates/dpp-domain/schemas/<product-group>/`,
2. a lens bridging the previous version to it, and
3. a frozen fixture for the new version.

`Passport::from_stored` then upcasts a stored document through the registered lens chain, one
version at a time, and stops at the first version the types read. A later lens may drop a value the
types still hold: the step to battery v3.0.0 drops the keys that version has no place for. Such a
lens is marked lossy. It is for showing a passport as a newer version beside the passport itself, and
a stored read never uses it. A document that only such a lens would make readable is kept whole, as
described below.

`validate_passport` holds a passport to the schema version it **declares** when it is written. So a
draft of an earlier version can still be edited, and a published passport of one can still change its
status. Its content is frozen, and a correction needs a new passport. A document so old that the
read converts it, from a bare `gtin` to a `productIdentifier` for example, keeps the version it
declares and is held to the form it has now, within the same major version.
`validate_product_group_data` has only the data, so it holds it to the current version.

If the direct read and lens-upcast read both fail, `from_stored` has one narrower fallback:
for a **known** product group, it validates the complete `productGroupData` payload against
the schema version recorded on that document. If that schema accepts the payload, the read
keeps the original tagged object and the typed deserialization error as
`ProductGroupData::Unread`. This covers, for example, a thirteen- or fourteen-digit GS1
identifier whose shape passes JSON Schema but whose check digit the typed identifier refuses
(GS1 General Specifications Standard, Release 26.0, §7.9.1). The payload is serialised back
unchanged; it is not upgraded or repaired.

This is a stored-read fallback, not an input relaxation: deserialising a request body into
`ProductGroupData` still refuses a bad GTIN. A payload the recorded schema rejects, an unknown
product group, or an envelope failure is still refused by `from_stored`. `Unread` is never
eligible for a write: first publish and typed validation refuse it as **not evaluated**, and a
registry coherence check does the same rather than passing with no typed fields to compare.

**A lens may refuse, and the schema gate decides whether the raw fallback applies.** Battery
documents before `v2.5.0` may lack `batteryType`, which `v2.5.0` made required because Annex VI
Part A point 2 makes the category mandatory public content. If the recorded older schema
accepts such a document but no lens can supply the category, the read retains it as `Unread`;
it does not invent a regulatory claim, and the write gate refuses the unevaluated data. If the
recorded schema rejects it, `from_stored` still refuses it.

**None of this reaches the envelope.** There is no envelope lens, so an envelope change
has exactly one allowed form: additive, per §3.

**A reading is not a migration.** `from_stored` returns a document as the current types
describe it, and stops there: what is stored does not change. Two things make that
reading differ from the stored bytes when nobody has edited anything:

- a lens hop: 0.22.0 rewrote every product group's `gtin` as a scheme 1
  `productIdentifier`;
- an additive field, which reads as its default and is serialised back as that default
  unless it is `skip_serializing_if`.

For a draft, writing the reading back is how a record reaches the current shape. For a
published passport it is not. Its stored bytes are what its signatures commit to, so a
consumer that writes the whole reading back over one changes signed content, and a store
that guards that content refuses the write, although the only change the consumer meant
to make was, say, the status. A consumer that changes a published passport writes back
only what it changed. Nothing in this repository can see a consumer get this wrong, which
is why the release checklist runs one before publishing ([RELEASE.md](../governance/RELEASE.md),
step 10).

**Reading may ignore what it does not know. Saving may not.** `Passport` ignores an unknown
key so that a document written by a newer build stays readable. After a rollback, during a
rolling upgrade, or when two releases share one store, an older build reads such a document,
changes it, and would write back only what it read. So `from_stored` compares the document
with what this build would write back, and records what is missing in `Passport::left_out`, as
JSON pointers:

- a key at any depth, in the envelope or in `productGroupData`, whatever schema version the
  document names;
- a value read as a catch-all. An unknown carbon footprint life-cycle stage reads as `Other`,
  and saving that would replace the declared one. Every `#[serde(other)]` variant is named
  `Other`, and a test holds that, because the comparison knows it by that name. A battery
  chemistry is not one of these: an unknown one keeps its name.

A document that went through a lens is compared after it, and a payload kept as `Unread` is
written back unchanged. The passport can be read and shown. Publishing it, for the first time or
again, and the default `patch_fields` are refused with `DppError::LeftOut`, which names the
pointers: the first 100, or fewer once they hold 64 KiB of text. Suspending, retiring,
deactivating and superseding it are not refused: they change only the status, and a recall must
not wait for a newer build. A store that writes whole documents calls
`Passport::check_nothing_left_out` in its own `create` and `update`, and a back-up provider
before it writes a copy: nothing in this repository can see one that does not. A newer schema
version is no reason to refuse on its own; a passport read in full can be saved.

A type that starts to write a stored value in another place, as `ComponentRef` did when it took
the bare reference into `reference`, must say so in `crates/dpp-domain/src/passport/left_out.rs`.
Otherwise the stored key looks lost, and every document that holds it can no longer be saved. The
same file lists the fields inside the envelope's objects that are not written when they are empty.

The check protects only a build that has it. An older release without it must not write to a
store that a newer one has used.

---

## 5. The second surface: stored is not the only one

A field in the **signed public view** is on disk *and* on the wire between operators, and
the two surfaces need opposite failure behaviour.

| | Stored document | Fetched document |
|---|---|---|
| Whose bytes | this deployment's own database | another operator's deployment |
| Signed? | yes | yes |
| Can it be rewritten? | **yes**, by its owner | **never, by anyone** |
| Right failure mode | **loud**: name a problem its owner can fix | **tolerant**: it must keep parsing indefinitely |

For a stored document that fails its recorded schema, refusing to read is a good failure: it
is visible, and the owner of the bytes can migrate them. A schema-valid payload that only the
current typed model cannot read is instead retained as `Unread`, but cannot be written or
given a passing typed check.

For a fetched one it is not. A passport fetched from another operator is signed and
belongs to them. It cannot be migrated into a new shape, not by us, and not by them
without breaking their own signature. **A reader that refuses it refuses data that is
correct, current and unforgeable, permanently.**

The refusal is not quiet either. The verification walk that reads a fetched passport's
component references reports anything it cannot parse as a malformed reference, and the
evidence dossier grades a malformed reference as an integrity violation, alongside a hash
mismatch and a cycle. A deployment that upgraded would therefore report one that had not
as having a **tampered** bill of materials, on evidence that is only a version difference.
Deployments are independent and per operator, so that version skew is the normal steady
state, not a migration window.

**Rule:** for any field in the signed public view, decide compatibility from the *fetched*
column. It is strictly stricter than the stored one, and the stored analysis alone has
already given the wrong answer.

Integral decimal and exponent spellings that JSON Schema draft-07 §6.1.1 already considers
integers may be normalized during typed reads; this is a read tolerance, not a stored-data
rewrite, and does not change RFC 8785 canonical bytes within its exact-integer range.

---

## 6. What is enforced, and what is not

`schema_compat.rs` holds one frozen document per `(product group, schema version)` and
asserts that each still reads through `from_stored`, and that writing the reading back loses
nothing. A fixture is written once and never
regenerated, because, in the file's own words, *a fixture regenerated from the current
schema would agree with the current schema by construction and could not catch anything.*

That is a real check, and it covers `productGroupData`.

**It gives the envelope no coverage at all.** The fixtures are `productGroupData`-shaped;
the surrounding envelope is built by `stored_passport` as a **JSON literal in the current
shape**. So the envelope half of every fixture is exactly what the file warns against,
regenerated to agree with the present, and a renamed envelope key passes the test
unnoticed.

That is why both envelope renames in §1 shipped. It is not an argument for weakening the
rule: it is why the envelope rule has to be followed by hand, and why a reviewer should
treat any diff touching `Passport`'s fields or `PASSPORT_WIRE_KEYS` as needing an explicit
compatibility argument rather than a green test run.

Closing the gap means a frozen *envelope* fixture, independent of product group. Worth
doing; not done.

**One envelope failure is refused at read time, but only once it is recorded by hand.**
`Passport` does not set `deny_unknown_fields`, so a stored document carrying a key this
build removed deserialises *successfully*, with the replacement field at its default.
`parentPassportRef` to `derivedFrom` did exactly that: a second-life passport loaded with
no error and no predecessor links. `REMOVED_ENVELOPE_KEYS` in
`crates/dpp-domain/src/passport/record.rs` lists each removed key with its replacement,
and `Passport::from_stored` refuses any document carrying one with
`DppError::RemovedEnvelopeKey`. A direct `serde_json::from_value::<Passport>` bypasses that
check and still drops the key silently.

`removed_envelope_keys_name_real_replacements` holds the list to `PASSPORT_WIRE_KEYS`.
Nothing checks that a rename was added to it in the first place. A document with a forgotten key
reads without it, and only saving it is refused (§4).

---

## 7. If you have to break it anyway

Sometimes the right change is non-additive and has no lens, most obviously an envelope
rename. The rule then is not "never" but **"say so, and say what it costs"**:

- State it in `CHANGELOG.md` under `### Breaking`, with the migration a holder of existing
  documents must run.
- Say which failure mode it has: refusing to load, or loading with the field silently
  missing. The second is worse and must never go unstated.
- Close the silent one: add the old key and its replacement to `REMOVED_ENVELOPE_KEYS`, so
  `Passport::from_stored` refuses a document still carrying it and names the replacement
  (§6). Entries are permanent: a key removed two renames ago is still a key some stored
  document may carry.
- Record why it was acceptable *now*. Every such change so far rested on there being no
  published passports to strand. **That stops being true at the first real one**, and
  after that an envelope rename must keep the old key, or ship a one-time document rewrite
  in the publish pipeline.
- A rewritten document no longer verifies against a signature that covers the old key
  names. No envelope rename leaves a signed, published passport intact without a migration
  written for it.

This rule is cheap to follow now and impossible to retrofit later, which is why it is
written down before anyone has been hurt by it in production.
