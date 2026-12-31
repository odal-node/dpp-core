# Digital Product Passport data model

The canonical data structures for every Digital Product Passport: the reference for the
domain types in `dpp-domain`, the JSON Schema fields, and the signed payload.

> **Last read against the code:** 2026-12-31, with `BatteryData` v3.0.0 and `TextileData`
> v1.4.0. Field-level detail lives in the types and schemas; this document describes shape and
> rules, not every column.

---

## 1. Design principles

1. **Anchored in regulation.** Every mandatory field maps to a specific article in a
   delegated act or in the ESPR. Fields with no regulatory source are labelled
   `internal`.
2. **Versioned schemas.** Every passport records its `schema_version`. A new
   regulatory schema does not invalidate old passports.
3. **Extensible by product group.** The base `Passport` struct holds the fields shared
   by every product group. Product-group-specific data is a typed enum variant
   (`ProductGroupData`). A new product group needs a new variant and a new JSON Schema,
   and no change to the base type.
4. **Provisional and strict fields.** Fields from adopted delegated acts are **strict**
   (legally mandatory). Fields from working-group drafts are **provisional** and may
   change when the act is adopted.
5. **Append-only lifecycle.** No passport record is deleted. State transitions are
   append-only audit entries, and retirement is a state, not a deletion.

---

## 2. Passport lifecycle

```mermaid
stateDiagram-v2
    [*] --> draft
    draft --> active: publish (signs)
    draft --> retired
    active --> suspended
    active --> retired
    active --> superseded: amend or supersede
    active --> deactivated: end of life
    suspended --> active: re-validate and publish
    suspended --> retired
    suspended --> deactivated
    retired --> [*]
    superseded --> [*]
    deactivated --> [*]
```

`PassportStatus::can_transition_to` is the authority for this diagram.

| State | Wire name | Publicly resolvable | Meaning |
|---|---|---|---|
| `Draft` | `"draft"` | No | Under construction; not visible through the QR code |
| `Published` | `"active"` | Yes | Signed; `jws_signature` is set; `retention_locked = true` |
| `Suspended` | `"suspended"` | No | Temporarily hidden: recall, regulatory hold or dispute. The JWS is kept |
| `Retired` | `"retired"` | Read-only | Publication life over; kept for regulatory record-keeping; immutable. **Not EN 18221 clause 4.2 archiving**, which keeps the historical versions of a passport that is still live |
| `Superseded` | `"superseded"` | Read-only | Replaced by a newer passport whose `supersedes_id` points back here |
| `Deactivated` | `"deactivated"` | Read-only | End of life: the product was recycled, destroyed (citing a derogation where ESPR Art. 25(1) bars it), exported or lost. The typed reason is on the end-of-life event (`dpp_domain::eol`) |

**Transition rules:**

- `Draft -> Published` requires every `strict` field for the declared product group to be
  present and valid.
- `Published -> Suspended` requires an authenticated action with a stated reason.
- `Suspended -> Published` requires the product-group data to be readable as typed data, and
  every actor identifier to pass its check. The content requirements are not run again: they are
  judged at first publish, so a later change to them cannot strand a passport that was lawfully
  published under an earlier one.
- `Retired`, `Superseded` and `Deactivated` are terminal and accept no transition.

The domain's `Published` serialises to the wire value `"active"` and back, which matches
the EU registry's terminology.

---

## 3. Core fields

### 3.1 Base passport (`Passport` struct)

Every passport carries these fields, whatever its product group. Source:
`crates/dpp-domain/src/passport/record.rs`.

**`PASSPORT_WIRE_KEYS` in that file is the authority**, not this table. It is a `const`
the tests assert against, so it cannot drift. The table is a reading aid, only as fresh
as its last edit; if the two disagree, the constant is right.

| Field | Rust type | JSON name | Description |
|---|---|---|---|
| `id` | `PassportId` | `"id"` | Unique passport identifier |
| `batch_id` | `Option<String>` | `"batchId"` | Optional batch or lot identifier (ESPR Art. 9). Free text, except on a batch-level passport, whose carrier prints it as GS1 AI 10: there it is one to twenty CSET 82 characters, and required |
| `serial_number` | `Option<String>` | `"serialNumber"` | The **manufacturer's** serial for this physical unit, where the passport is item-level. Distinct from `carrier_serial`, which the label prints as AI 21. `Restricted`, and protected from patching |
| `product_name` | `String` | `"productName"` | Human-readable product name (ESPR Art. 9) |
| `product_group` | `ProductGroup` | `"productGroup"` | EU ESPR product group, the **dispatch key** (`battery`, `textile` and so on). Selects the schema and the plugin |
| `applicable_instruments` | `Vec<InstrumentRef>` | `"applicableInstruments"` | The acts that applied at issuance, **recorded, not computed**, and immutable afterwards (see §3.5) |
| `content_specifications` | `Vec<String>` | `"contentSpecifications"` | The identifiers of the content specifications the passport follows: for a battery registered with the EU registry, the Commission's specification IRIs, one per level. **Recorded, not computed**, like `applicable_instruments`, and never fetched. Each entry is a non-empty absolute `http` or `https` IRI and none repeats (checked at write time; reading refuses nothing). Public, and protected from patching. Omitted when empty |
| `granularity` | `Option<Granularity>` | `"granularity"` | Model, batch or item level, an ESPR Art. 9(2)(d) delegated-act decision. `None` where no act has fixed one, which is every ESPR product group today; a battery passport is item level by Reg. (EU) 2023/1542 Art. 77. Also decides what the carrier prints after the GTIN: nothing at model level, the batch at batch level, the carrier serial at item level or when `None`. A stated level must agree with `batch_id` and `serial_number` |
| `manufacturer` | `ManufacturerInfo` | `"manufacturer"` | Nested: who made the product and how to reach them (§3.2) |
| `materials` | `Vec<MaterialEntry>` | `"materials"` | Bill-of-materials entries |
| `co2e_per_unit` | `Option<CarbonFootprint>` | `"co2ePerUnit"` | CO₂e per unit, as the operator declared it; the calculated figure is `ComplianceResult::co2e_score` |
| `repairability_score` | `Option<RepairabilityScore>` | `"repairabilityScore"` | Structured `{overall, criteria}`, not a bare number |
| `compliance_result` | `Option<ComplianceResult>` | `"complianceResult"` | Outcome of the last determination |
| `lint_result` | `Option<LintResult>` | `"lintResult"` | Advisory findings, for the operator. `None` until a lint pass has run. In no view of the passport |
| `product_group_data` | `Option<ProductGroupData>` | `"productGroupData"` | Typed product-group-specific data (tagged enum) |
| `personal_data` | `BTreeMap<String, PersonalDataStatement>` | `"personalData"` | The operator's statement about personal data for each field its schema marks `x-personal-data`, keyed by the field's dotted path. A marked field with a value is refused at write time without one. The personal data itself is never in the passport: a statement says nothing is held, or names an erasable record held outside it and its GDPR Art. 6(1) basis. Shown only to readers that see the field, never to the public. Omitted when empty |
| `status` | `PassportStatus` | `"status"` | Lifecycle state (see §2) |
| `qr_code_url` | `Option<String>` | `"qrCodeUrl"` | Public URL for QR code resolution |
| `carrier_serial` | `Option<String>` | `"carrierSerial"` | The serial the label prints as GS1 AI 21, one to twenty CSET 82 characters. `None` means the default, twenty hex characters from the passport id. A successor carries its predecessor's here, so a printed label finds every version. Public |
| `jws_signature` | `Option<String>` | `"jwsSignature"` | Compact JWS over the **full** canonical payload, using the signing key's algorithm |
| `public_jws_signature` | `Option<String>` | `"publicJwsSignature"` | JWS over the **public projection**, a different redaction, so never interchangeable with the above |
| `disclosure_signatures` | `BTreeMap<String, String>` | `"disclosureSignatures"` | Signatures over the non-public views, keyed by disclosure set (e.g. `public+restricted`), never by the name of a reader |
| `created_at` | `DateTime<Utc>` | `"createdAt"` | Record creation timestamp |
| `updated_at` | `DateTime<Utc>` | `"updatedAt"` | Last modification timestamp |
| `published_at` | `Option<DateTime<Utc>>` | `"publishedAt"` | First publish timestamp |
| `placed_on_market_date` | `Option<NaiveDate>` | `"placedOnMarketDate"` | Fixes which law governs. Never defaulted to today: a determination that depends on an absent value has no answer, and the model says so |
| `schema_version` | `String` | `"schemaVersion"` | Semver of the product group schema used for validation |
| `retention_locked` | `bool` | `"retentionLocked"` | Set permanently on first publish; prevents deletion |
| `version` | `u32` | `"version"` | Monotonic counter; `1` on first publish |
| `supersedes_id` | `Option<PassportId>` | `"supersedesId"` | The passport this record supersedes. `None` for first versions |
| `derived_from` | `Vec<DerivationRef>` | `"derivedFrom"` | Cross-operator predecessors this unit derives from, each typed with its Art. 77(7) operation. Plural because the article is. Omitted when empty |
| `component_refs` | `Vec<ComponentRef>` | `"componentRefs"` | Cross-operator references to constituent passports, each with an optional `quantity` and `role` that the library carries and never interprets. Omitted when empty |
| `life_status` | `Option<LifeStatus>` | `"lifeStatus"` | Product-life status from Battery Regulation Annex XIII point 4(c): `original`, `repurposed`, `re-used`, `remanufactured` or `waste`. Separate from `status`, the publication lifecycle. Classified `Individual`. `None` where the product group's act defines no such status. See [PRODUCT-LINEAGE.md](PRODUCT-LINEAGE.md) |
| `retention_until` | `Option<DateTime<Utc>>` | `"retentionUntil"` | How long the record must stay available. **The host sets it** before it publishes, from the years `InstrumentCatalog::retention_for` returns ([PUBLISHING.md](PUBLISHING.md)) |
| `product_id` | `Option<Uuid>` | `"productId"` | Opaque link to an internal product-template record. **Not a legal identifier** |
| `commodity_code` | `Option<DeclaredCommodityCode>` | `"commodityCode"` | CN code, kept as written: the type holds any string and `validated()` says whether it is a valid `CommodityCode`, so a stored or fetched passport never stops reading over it. Absent rather than guessed: a registry that requires it refuses the registration instead of the issuer inventing a classification |
| `operator_identifier` | `Option<String>` | `"operatorIdentifier"` | The operator **at signing time**, covered by the signature. Reading it as "who is responsible today" is wrong for any passport that has changed hands |
| `responsible_operator` | `Option<ResponsibleOperatorSnapshot>` | `"responsibleOperator"` | The economic operator answerable for the product: name, contact details, identifier, and the law that makes it so (ESPR Annex III point (k)). By value, like `facility`. A change of operator needs a corrected successor |
| `facility` | `Option<FacilitySnapshot>` | `"facility"` | A snapshot, so a retired facility never orphans a published passport. Carries a country, an address string, and optionally a `locality` and a `region`, the place of manufacture of Reg. (EU) 2023/1542 Annex VI Part A point 3 |
| `seal` | `Option<SealedEnvelope>` | `"seal"` | eIDAS qualified electronic seal over `jws_signature` |

### 3.2 ManufacturerInfo

Nested struct within `Passport.manufacturer`.

| Field | Rust type | JSON name | Description |
|---|---|---|---|
| `name` | `String` | `"name"` | Legal entity name. The **legal** one; the trading name is `registered_trade_name` |
| `address` | `String` | `"address"` | Postal address at which the manufacturer can be contacted |
| `country` | `Option<String>` | `"country"` | ISO 3166-1 alpha-2, checked against the assigned set, so `XX` is refused |
| `registered_trade_name` | `Option<String>` | `"registeredTradeName"` | Registered trade name or trade mark, where it differs from `name` (ESPR Art. 27(6)) |
| `registered_trade_mark` | `Option<String>` | `"registeredTradeMark"` | Registered trade mark, the third alternative Reg. (EU) 2023/1542 Art. 38(7) offers beside the name and the trade name. Omitted when absent |
| `electronic_address` | `Option<String>` | `"electronicAddress"` | Electronic means of communication: email or contact URL. **Not** `did_web_url`, which resolves keys and is not a way to reach a person |
| `website` | `Option<String>` | `"website"` | The manufacturer's web address, an absolute `http` or `https` URL (Reg. (EU) 2023/1542 Art. 38(7)). Beside `electronic_address`, not instead of it. Omitted when absent |
| `email` | `Option<String>` | `"email"` | The manufacturer's e-mail address: exactly one `@` with text on each side (Reg. (EU) 2023/1542 Art. 38(7)). Omitted when absent |
| `telephone` | `Option<String>` | `"telephone"` | The manufacturer's telephone number, non-blank, no format imposed (Reg. (EU) 2026/405 Annex VI Part A(b)). Omitted when absent |
| `did_web_url` | `Option<String>` | `"didWebUrl"` | `did:web` URL for DID document resolution |
| `identifier` | `Option<ActorIdentifier>` | `"identifier"` | The manufacturer's own unique identifier, EN 18219 clause 6 typed, the type the responsible operator uses. Carried whoever the responsible operator is. Omitted when absent |

ESPR **Art. 27(6)** requires the name, registered trade name or trade mark, postal
address and electronic means of communication **on the public part** of the passport.
`manufacturer` has no `PASSPORT_FIELD_DISCLOSURE` entry and so defaults to `Public`; for
these fields that is the requirement, not an omission. Art. 27(6)'s requirement that
*"the address shall indicate a single point"* is a property of the content and is **not**
enforced.

### 3.3 MaterialEntry

Elements of `Passport.materials`, the bill-of-materials entries.

| Field | Rust type | JSON name | Description |
|---|---|---|---|
| `name` | `String` | `"name"` | Material name |
| `weight_kg` | `f64` | `"weightKg"` | Weight in kg |
| `recycled_pct` | `Option<f64>` | `"recycledPct"` | Recycled content percentage (0 to 100) |
| `country_of_origin` | `Option<String>` | `"countryOfOrigin"` | ISO 3166-1 alpha-2 country of origin |

### 3.4 Product group and product-group sub-classification

`ProductGroup` is the **only** dispatch key: it selects the schema version and the Wasm
plugin. `Passport` has no cross-group sub-classification field. An earlier
`product_category: Option<ProductCategory>` envelope field was removed after measurement
found it had no readers here or in a host that consumes this crate. Every product group
that classifies sub-types does so with its own field, under its own name, sourced from
its own regulation:

| Product group | Field | Source |
|---|---|---|
| `battery` | `battery_type` | Battery Reg. 2023/1542 Art. 1(3): closed, five categories, required |
| `construction` | `product_family` | The CPR calls the axis a product family: `"cement"`, `"concrete"` and so on |
| `detergent` | `product_type` | `"laundry"`, `"dishwashing"` and so on. Not `format`, which is the physical presentation of the same type |
| `steel` | `product_category` | `"flat"`, `"long"` and so on |
| `electronics` | `product_category` | `"smartphone"`, `"other-mobile-phone"`, `"cordless-phone"`, `"tablet"`: closed, Reg. (EU) 2023/1670 Art. 1(1) |
| `furniture` | `product_type` | No regulatory source yet |
| `tyre` | `tyre_class` | `"C1"` and so on |
| `aluminium` · `textile` · `mattress` · `toy` | *(none)* | No act defines a category axis for these. `aluminium` and `textile` declared one in the catalog until it was removed: aluminium's values were its `productionRoute` enum, and textile's were defined by no schema at all |

This table is the third place the same fact is written down, after each group's
`productCategories` and `CATEGORY_PROPERTY` in `crates/dpp-domain/src/product_group/group.rs`.
Three hand-maintained lists of one fact had drifted apart in both directions before this
was reconciled. The first two are now checked against each other:
`product_categories_are_legal_values_of_their_schema_enum` holds every catalog category to
the schema enum that `ProductGroup::product_category_values` reads through
`CATEGORY_PROPERTY`. Nothing checks this table.

**Rules:**

1. A plugin host dispatches compliance **only** on `ProductGroup`. A plugin is selected by
   product group, never by a field inside the group's data.
2. These fields are plain product group data. A plugin *may* read one to choose an
   internal rule path, but it never changes which plugin runs.
3. The names and shapes are deliberately uneven: they follow what each product group's
   own act defines, not a normalised cross-group vocabulary. Only `battery_type` is a
   closed, required, typed enum, because Art. 1(3) is a named enumeration in law, which
   is not true of the others.

`Passport::validate()` enforces that `productGroup` matches the product group of
`productGroupData` when the latter is present.

### 3.5 Applicable instruments: the law is not on the product group

A product group does **not** determine the law that governs it, and the model does not
pretend otherwise. `ProductGroupDescriptor` carries identity, scope, schema versions,
disclosure classes and a plugin binding, and no legal fields at all. Status, legal
basis, dates, retention and granularity are properties of an **(act, product group)
pair** and live on `InstrumentBinding` in the second catalog. The passport obligation is
set per act on `Instrument`, and a binding may override it for one product group. See
[ARCHITECTURE.md](ARCHITECTURE.md) §`dpp-domain`.

Three records replace what used to be one:

| Record | Answers |
|---|---|
| `Instrument` | *What is this act?* Id, CELEX, `InstrumentKind` (Framework · Delegated · Direct · Adjacent), `InstrumentStatus`, `CurrencyCheck`, and its `PassportObligation` |
| `ProductGroup­Descriptor` | *What is this group and how is it served?* Key, title, schema versions, product categories, disclosure, plugin |
| `InstrumentBinding` | *What does this act do to this group?* One per pair: status, legal basis, dates, retention, granularity |

**Why a set and not a field.** ESPR **Art. 5(7)** lets one delegated act cover many
product groups and lets a group-specific act supplement a horizontal one, and the
Regulation has **no precedence rule anywhere**, so overlapping acts *accumulate*.
Applicable instruments are therefore a set, and the governing requirement is the union.

**Folds are unions, never precedence.** Retention is the **maximum** (periods are
floors). The passport due date is the **earliest** (once the first act's date arrives, a
passport is owed). Granularity is the **most granular** (an item-level record satisfies a
model-level requirement). Provenance folds too: a compound retention figure is `Sourced`
only if *every* contributing figure is.

**"May this bind?" is never folded to a boolean.** `InstrumentCatalog::determinable_for`
returns the (instrument, binding) pairs, not a yes or no, because a determination is
always made *under a named act*. A caller that only learns "yes" cannot say what it is
asserting against, which is how a determination once came to be emitted against an
obligation that did not exist.

**`InstrumentStatus` says an act exists; `CurrencyCheck` says it is still law.** The
first is legislative progress and never moves once an act is adopted: a repealed act
stays `Adopted`. The second records what a status check found and **when**: `InForce`,
`Consolidated { asOf }` or `Repealed { by, on }`, plus a `checkedOn` date, because a
currency claim without a date decays silently and a two-year-old check reads exactly
like one made this morning. It is recorded for every adopted act and for no other, which
is a tested invariant. `None` means *not checked*, never *current*:
`Instrument::is_current_law` fails closed on it, while
`InstrumentStatus::has_citable_text` stays true for a repealed act, since quoting one
for history is the case it exists to permit.

**`PassportObligation` has four answers**, not an optional date: `Required { from }`,
`NotRequired`, `DisplacedBy { system, basis }` and `IncludedIn { basis }`. `DisplacedBy`
is ESPR **Art. 9(4)(b)**: an act whose information duty is met through another system,
such as EPREL. Without it, an act that creates real obligations but *no passport* could
only be recorded as "no date yet", which reads as "a passport is coming". `IncludedIn` is
an act that creates no passport but whose content another act's passport must carry:
Regulation (EU) 2024/1252 **Art. 28(6)**, *"shall be included in that product passport"*.
It is for an operative duty only; a recital saying a passport "should" carry something,
as Regulation (EU) 2025/40 recital 70 does, stays `NotRequired`. Determinability and
passport duty are **independent predicates**: ESPR Arts. 24 and 25 bind today and impose
no passport at all.

**Recorded, not computed.** `applicable_instruments` is written at issuance and is
immutable in both senses: it is in `PROTECTED_PATCH_FIELDS` and absent from
`RETENTION_MUTABLE_FIELDS`. Corrections go through supersession. `InstrumentRef` also
carries a `RecordedBasis` of `Catalog` or `Operator`. `Operator` is not a fallback: it is
the case where an act reaches a product whose group no catalog models and the operator
must assert it.

---

## 4. Product group extensions

Product-group-specific data is stored in `ProductGroupData`, a tagged enum. Each variant
has its own struct and a JSON Schema at `schemas/{product-group}/v{version}.json`.

**Serde:** `ProductGroupData` uses `rename_all = "camelCase"` with the internally tagged
format.

### 4.1 Battery product group (`BatteryData`), schema v3.0.0

Source: Battery Regulation (EU) 2023/1542. The battery passport is mandatory from
18 February 2027.

**This section does not list every field.** `BatteryData` carries 93, and a
hand-maintained copy of that list is the same drift that let four Annex VI Part A fields
sit in the type for seven schema versions with no schema property to validate against.
The authoritative pair is:

- `crates/dpp-domain/src/product_group/data/battery/data.rs`: the type, with a
  regulatory citation on each field's doc comment.
- `crates/dpp-domain/schemas/battery/v3.0.0.json`: the wire contract, with an
  `x-disclosure` class on every property. `additionalProperties` is `false`, so a field
  the type emits that the schema does not declare fails validation. It has 77 fields. The
  type has these and 16 legacy ones, which only an earlier version declares. `crates/dpp-domain/src/product_group/tests/schema_parity/` asserts
  that the two sets are equal, in both directions and at every depth, for every typed
  product group: a sample with every `Option` set is serialised and its keys are compared
  with the current schema's properties, and for batteries with those of v2.12.0 too. A schema alternative the sample does not select
  is compared through a value listed beside the sample.

**Required** (5, the only fields a passport cannot omit in any category):
`productIdentifier`, `batteryChemistry`, `nominalVoltageV`, `nominalCapacityAh`,
`batteryType`. `co2ePerUnitKg` was required until v2.8.0. It is optional now, and barred
for EV, LMT and industrial batteries, because the carbon footprint it would be read as is
deferred. Everything else is `Option` because the obligations are **per category**: a
field mandatory for an electric-vehicle battery may be "not to be filled or displayed"
for an LMT one. That constraint lives in `dpp_rules::batteries::passport_content`, which
the publish gate enforces, rather than in the schema. The gate refuses a first publish
that omits a mandatory field, and equally one that states a field the table marks not to be
filled for the battery's category and facts, such as a recycled share, the carbon footprint
figures or the exhaustion threshold of a non-EV battery. A key holding `null`, or text that is
only whitespace, states nothing and is neither. The battery identification (Art. 38(6)) is any
one of `batteryModelId`, `batteryProductNumber` and `batteryOtherIdentificationElement`.

**The table follows version 5 of the Commission's guidance (23 December 2026), and each data
point is owed through the key that states the format the guidance gives it.** The marking of
Art. 13(4) (data point 41) is `separateCollectionSymbolApplied`. It is owed, and a `false` is
refused: no battery is exempt from the symbol, so it would say that the requirement is not met.
The EU declarations of conformity (43) are `euDeclarationsOfConformity`. The detailed composition (46, free text) is
`detailedComposition`. The part numbers and the contacts of sources for replacement spares (47,
web link(s)) are one data point, carried by `sparePartsDocument`, any one reference of which
satisfies it. The structured `cathodeMaterial`, `anodeMaterial` and `electrolyteMaterial`,
`componentPartNumbers` and `sparePartsContacts` are optional: losing a row never bars a key. The rated capacity of point 1(g) (25) repeats the
capacity of data point 11 and has no row, as the composition of point 1(b) (16) has none; the
optional data points 5, 40 and 72 have none either, as the table has no optional level.

**A new battery leaves its state of health and its use without a value.** They do not exist yet, and
an invented figure would be signed. The guidance allows it for data points 61 to 66 and 68 to 71, and
makes them mandatory once the battery is used. No field says that a battery is new. It is when its
`batteryStatus` is `original` and its data shows no use. A use is shown by a cycle, an event or a
reading in `usageHistory`, by a throughput, a cycle or a harmful event in `expectedLifetime`, or by a
date of putting into service that is not the placing date. A count of zero shows none.

| | EV | LMT | Industrial |
|---|---|---|---|
| New | nothing | nothing | nothing |
| Used, health | `socePct` | the remaining capacity (as a share or in Ah) and the self-discharge (the rate or the series) | nothing |
| Used, use | the number of cycles, the negative events, the temperature and the state of charge (each as a histogram or as readings) | the same | the same |

The gate does not ask for the values that Annex VII has "where possible", because whether that is so
cannot be seen in the data. For an industrial battery the whole health list depends on whether it is
stationary storage with a management system, which the table does not see either. The list of the other
category is not to be filled, and naming it without a value is refused too. The battery plugin tells the author of a
new battery what is not yet available, and never that the point is met. Without a status the gate asks
for it, and names what waits on it.

**One more row depends on facts about the battery.** `dueDiligenceUrl` (Annex XIII point
1(d)) is not filled for a battery placed on the market before 18 August 2028, and is owed
from that date unless Art. 47 takes the battery out of scope. The date is the one by which
Art. 52(3) has the report published, since Regulation (EU) 2026/2835, and data point 19 of
the guidance has the same. The due diligence obligations themselves apply from 18 August
2027 (Art. 48(1)), so a battery placed in between is under the chapter and does not yet carry
the address.
`dueDiligenceOperatorScope` declares whether the operator is under the turnover
threshold, and a repurposed, re-used or remanufactured `batteryStatus` is the
second-life exemption. So the placing date (`placedOnMarketDate`, on the envelope or
here) and, from that date, the declaration are facts the publish gate needs. When one is
absent it refuses, naming the fact and the fields waiting on it, rather than guessing.
The declaration is labelled `conformity`: it is the operator's statement of its own
position, for authorities to verify, and no point of Annex XIII shows it to anybody
else.

**Shape.** The fields group by the Annex XIII point that governs who may see them, which
is also what `x-disclosure` records:

| Class | Annex XIII | Reader | Examples |
|---|---|---|---|
| `public` | point 1, including Annex VI Part A via 1(a) | anyone | chemistry, voltages, recycled content, place and date of manufacture |
| `restricted` | point 2 | authorities, and repairers, remanufacturers, second-life operators and recyclers | the weight and origin of a critical raw material |
| `composition` | point 2(a) | whoever reads `restricted` | cathode, anode and electrolyte materials, the detailed composition |
| `parts` | point 2(b) | whoever reads `restricted` | part numbers, contacts and documents for spares |
| `dismantling` | point 2(c) | whoever reads `restricted` | the dismantling documents |
| `safety` | point 2(d) | whoever reads `restricted` | the documents on safety measures |
| `conformity` | point 3 | authorities only | test reports |
| `individual` | point 4 | the battery's purchaser, and whoever acts for them | measured performance, state of health, status, use history |

`restricted` is the whole of point 2, and the four classes under it are its parts. A reader of
`restricted` reads all four, and no reader has only some of them today. An act under Art. 77(9)
can give one reader the composition and withhold the part numbers, and then only the table of
readers changes. That holds for a passport whose schema version names the four classes. An earlier
version has one class for the whole point, so a reader of only some letters would see nothing of it
there. A field that a schema puts in two parts is for whoever reads the whole.

Point 4 is per **item** rather than per model, so those fields nest into
`DynamicPerformance`, `StateOfHealth`, `UsageHistory` and `ExpectedLifetime` instead of
sitting flat. A declared model figure and a measured one are different claims and must
not sit side by side under near-identical names.

**v3.0.0 follows release 2.0.0 of the Commission's battery passport model** (17 December 2026).
It is the first version that takes keys away and writes a value in another form:

- **The chemistry is a list.** A pack that mixes two chemistries states both. A chemistry on the
  Commission's battery-chemistry list is stated by its code, `lithiumIonLFP` for example, and any
  other one as text. The schema does not enforce the list, because the Commission can add to it.
  The library does: `dpp_rules::batteries::chemistry` has the codes, and an author who writes
  `LFP` in the list is told the code. A text that reads like a listed chemistry, `LiFePO4` for
  example, is a question to the author and is never replaced.
- **The status, the chemical symbols, the units of a histogram and the critical raw materials are
  stated by the Commission's codes** as well: `reused`, `cadmiumSymbol`, `leadSymbol`, `hour`,
  `degreeCelsius` and, for example, `cokingCoal`. The law closes the first two lists, so the schema has
  them. The list of raw materials is in `dpp_rules::batteries::critical_raw_material`, and a name that is
  not on it is refused when the passport is written. The envelope's `lifeStatus` keeps the words of the
  annex, `re-used` among them, because it has no version to change with.
- **Each document of points 1(r), 2(b) to 2(d) and 3 states a SHA-256 digest**, and there can be
  several declarations of conformity.
- **The remaining capacity and the self-discharge rate of `stateOfHealth` are optional**, because a
  new battery has none yet. The content table asks for them once the battery is used.
- **`sohMethodology` is `individual`**, as the state of health it explains is, and
  `initialSelfDischargeRate` is `public`.

A passport written under an earlier version keeps its form. `BatteryChemistries` remembers that it
was one text and writes back that text, `AsWritten` does the same for a code that had another word, so
the signature over them still fits, and
`validate_passport` holds a passport to the version it declares. The tests of
`crates/dpp-domain/src/product_group/tests/battery_before_v3.rs` hold this.

**Legacy fields.** Sixteen fields of the type, and `usage_history.negative_events`, have no place in
v3.0.0. A new passport leaves them empty, and a stored one keeps its value under the name it was
written with. Each says in its doc comment what superseded it: `state_of_health_pct`,
`round_trip_efficiency_pct`, `internal_resistance_mohm`, `battery_passport_number`,
`marking_information`, `voltage_temperature_range`, `eu_declaration_of_conformity_document`, and
the superseded keys of the table below. `carbon_footprint_class` and its two ruleset keys, which
`carbonFootprintDeclaration.performanceClass` supersedes, are still in the schema. The type's own
doc comment gives the rule, and explains why deletion is reserved for cases where keeping the field
is itself the defect.

**A superseded field gets a new key, never a new type.** A passport written by a newer
build is read by an older one, and an older build ignores a key it does not know but
refuses a known key in a shape it does not accept. A fetched passport is signed and cannot
be rewritten, so a changed type would make it unreadable for good. Only a new major version may
break the rule, as v3.0.0 does for the chemistry: a build from before it does not know the version
and refuses such a passport. Schema v2.12.0 follows the rule for ten fields:

| New key | Supersedes | Holds |
|---|---|---|
| `euDeclarationOfConformityDocument`, superseded by `euDeclarationsOfConformity` in v3.0.0 | `euDeclarationOfConformity` | a `DocumentReference` |
| `dismantlingInformationDocument` | `disassemblyInstructionsUrl` | a `DocumentList` |
| `safetyMeasuresDocument` | `safetyMeasures` | a `DocumentList` |
| `testReportDocument` | `testReportResults` | a `DocumentList` |
| `wasteBatteryManagement` | `wasteBatteryInformation` | the ten Art. 74(1) items, each a text keyed by language |
| `chemicalSymbols` | `hazardSymbol` | every Art. 13(5) symbol, as a list |
| `extinguishingAgent` | `usableExtinguishingAgent` | a `LocalizedText` |
| `cycleLifeReferenceTest` | `expectedLifetimeReferenceTest` | a `LocalizedText` |
| `notInUseTemperatureRangeTest` | `notInUseTemperatureReferenceTest` | a `LocalizedText` |
| `usageHistory.negativeEventsDescription` | `usageHistory.negativeEvents`, a list of texts | one `LocalizedText` |

`wasteBatteryInformation` is never read as any one of the ten items: it holds one text and
says nothing about which item it answers. Two more fields are added beside fields that
stay current: `sparePartsDocument` (beside `componentPartNumbers` and `sparePartsContacts`)
and `detailedComposition`, free text keyed by language beside the structured material arrays. Each
Annex XIII point is owed once in the content table, through the key that states the format
the guidance gives it: `sparePartsDocument` owes point 2(b) and
`detailedComposition` owes point 2(a), and the keys beside them are optional and have no row.

**Fifteen values are keyed by language.** The European Commission's semantic model for
batteries (version 1.0.0) keys 15 text values by language: the ten waste items, the detailed
composition, the extinguishing agent, the reference tests of points 1(j) and 1(l), and the
negative events. Each is a `LocalizedText`, a map from a language tag to the text in that
language, written as the Commission's JSON object (`{"en-IE": "None recorded"}`) and marked
`x-multilingual` in the schema beside its `x-disclosure`. A tag is a two-letter ISO 639-1
language and a two-letter ISO 3166-1 country joined by a hyphen
(`dpp_rules::common::language::canonical_language_tag`). It is read without regard to letter
case and stored in canonical case, so `EN-ie` is stored as `en-IE`. A tag with no country (`en`),
with a script or a variant (`zh-Hant-TW`), or with a code that is not assigned (`zz-IE`,
`en-ZZ`, `en-UK`, and the withdrawn `iw`) is refused. A map holds at least one entry and no
blank text, and two keys that differ only in case are refused, so no text is dropped silently.
The entries are written in the order of their tags. The ten waste items and the detailed
composition are new in v2.12.0 and so take the type in place. The extinguishing agent and the
two reference tests were plain text in earlier versions, and the negative events a list of
texts, so each has a successor key beside it (the table above) and the legacy key stays
readable, is never given a language, and has no row in the content table. The negative events
are **one** text for each language and not a list: adding an event is an amendment of the text.
Both negative-events keys are marked as able to hold personal data, and a statement made about
the legacy key does not cover the successor. Which languages a market asks for, and whether the
texts of one passport agree with each other, are not decided in core.

The schema checks the shape of a tag, two letters, a hyphen and two letters in any letter case,
and the type checks the rest, so two things a valid document can hold are refused only on read:
a code that is not assigned, and two tags that differ only in case. A JSON Schema cannot hold a
list of assigned codes without restating it, and cannot compare one key with another.
`crates/dpp-domain/src/schemas/tests/typed_language.rs` pins both gaps.

A `DocumentReference` is a link, a media type, an optional title, an optional integrity and an
optional language.
The link is a locator, checked as an absolute `http` or `https` URL. The media type is
stored as the operator declares it, checked only as a bare `type/subtype` of RFC 6838
section 4.2 restricted names, and never fetched or guessed from the extension of the link.
The integrity is the digest the document is expected to have, in the W3C Subresource
Integrity syntax `<algorithm>-<base64 digest>`: one hash, `sha256`, `sha384` or `sha512`
in lower case, and the standard padded base64 of a digest of that algorithm's length
(`dpp_rules::common::integrity::check_integrity`). It is stored as declared and never
computed or checked against the document. The wider forms Subresource Integrity allows,
several hashes, options and the URL-safe alphabet, are refused. The Commission's semantic
model has no element for it, so the projection writes nothing for it. The language is the one the
document is written in, by the tag rule below, stored in canonical case and never detected from
the document; the projection writes it as the resource's `language`.

Five data points hold a **list** of references: `euDeclarationsOfConformity`,
`dismantlingInformationDocument`, `sparePartsDocument`, `safetyMeasuresDocument` and
`testReportDocument`. A `DocumentList` is never empty and never repeats a reference, which the
schema declares as `minItems` and `uniqueItems` and the type refuses on construction and on
read. From v3.0.0 the schema also requires the integrity there, as `sha256`: release 2.0.0 of the
Commission's model asks for a digest of each document, and SHA-256 is the one algorithm that both
it and Subresource Integrity have. The type still takes a reference without one, because a passport
of an earlier version may hold it. Release 1.0.0 of the Commission's model takes one resource for each of these elements, so its projection
emits the one resource of a one-item list and leaves the element out, with its reason, for a
list of several. The AAS projection of the dismantling information carries one reference element
for each document.

**The individual-battery tier gains optional members in v2.12.0, and none is derived.**
Every one is optional and carries `individual`. Each sits beside the member that carries
the point in Annex XIII point 4 or Annex VII, which stays as it is, or is a voluntary point
no member carries. Since v3.0.0 a histogram, a series and a capacity in Ah meet the point as the
member beside them does:

| New key | Beside | Holds |
|---|---|---|
| `usageHistory.chargingCycles`, `.dischargingCycles` | `chargeDischargeCycles`, the count of full cycles | each count on its own |
| `usageHistory.temperatureHistogram`, `.stateOfChargeHistogram` | `operatingConditions`, `stateOfCharge` | a histogram as recorded, its range unit pinned to the key |
| `expectedLifetime.harmfulEvents.hoursAboveTemperatureRange`, `.hoursBelowTemperatureRange`, `.hoursChargingAboveTemperatureRange`, `.hoursChargingBelowTemperatureRange` | the two totals of hours | the split of each total |
| `expectedLifetime.harmfulEvents.overchargeEvents` | `deepDischargeEvents` | the number of overcharge events |
| `stateOfHealth.remainingCapacityAh`, `.remainingPowerCapabilityW` (stationary and light-means set) | `remainingCapacityPct`, `remainingPowerCapabilityPct` | the measured value, in ampere-hours and watts |
| `stateOfHealth.selfDischargeRateSeries` (stationary and light-means set) | `selfDischargeRatePctPerMonth`, the current rate | dated rates, each with its unit, percent per month or per year |
| `dynamicPerformance.remainingUsableEnergyKwh` | the other measured figures of the block | the usable energy now, in kilowatt-hours |

A total and its halves are separate statements: a reader is not told that one is the sum of
the others, and the type does not check it. A measured value is stored and never computed
from a percentage, and a series is kept as it was recorded. The remaining usable energy sits
in `dynamicPerformance` because the electric-vehicle state of health holds the state of
certified energy and nothing else, and the stationary set is the annex's own list of five.

A histogram has a range unit, a value unit and at least one bin of a lower bound, an upper
bound and a non-negative value. The key fixes the quantity and so the range unit: the bounds
of `temperatureHistogram` are in `degreeCelsius` and those of `stateOfChargeHistogram` in `percent`,
and each key refuses the other's unit, in the schema and in the types `TemperatureHistogram`
and `StateOfChargeHistogram`, on construction and on read. `rangeUnit` stays in the document.
The bins are the ones the recorder chose and are never rebuilt from the dated readings. The schema and the type refuse the same histograms: the
schema language cannot compare a bin's two bounds, so neither does the type. A plain
figure, such as the hours or a measured value, is refused by the schema when negative and
read by the type as the number it is, as for every neighbouring figure; a document that
validates is one the type reads. The schema declares the same maximum, 4294967295, on every
count the type reads as a 32-bit integer, so that holds for them at the top of the range too.

**The public tier gains model-level values in v2.12.0, and none is derived.** Every one is
optional. Each is stored as declared and never computed from a figure beside it:

| New key | Beside | Class | Holds |
|---|---|---|---|
| `cycleLifeDischargeCRate` | `cycleLifeTestCRate`, which is the **charge** C-rate | `public` | the discharge C-rate of the cycle-life test, Annex XIII point 1(p) |
| `batteryProductNumber`, `batteryOtherIdentificationElement` | `batteryModelId` and the envelope's `batchId` and `serialNumber` | `public` | the two elements Art. 38(6) allows in place of a model identification with a batch or serial number, Annex VI Part A point 2 |
| `certifiedUsableEnergyKwh` | `ratedCapacityKwh`, `ratedEnergyWh` | `public` | the certified usable energy of the model, in kilowatt-hours |
| `powerToEnergyRatioWPerWh` | `originalPowerCapabilityW`, `ratedEnergyWh` | `public` | the ratio of Annex IV Part B point 2, in watts per watt-hour, as declared |
| `initialSelfDischargeRate.value`, `initialSelfDischargeRate.unit` | `stateOfHealth.selfDischargeRatePctPerMonth` and the series, which belong to one battery | `public` | the rate of the model when new and the unit it is stated in, percent per month or per year |
| `dueDiligenceAssurances` | `dueDiligenceUrl` | `public` | a `DocumentList`: one `DocumentReference` to each third-party assurance of a recognised due diligence scheme, each stated once |

The registered trade mark of Art. 38(7) is `manufacturer.registeredTradeMark` on the
envelope and needs no key here. The Commission's guidance does not list the points of the
other new keys, and lists the charge C-rate alone, which `cycleLifeTestCRate` carries. So
none of those has a row in the content table: an unlisted field answers `Unknown`, which
says nobody has read the guidance against it. The two identification elements are the
exception. Each has a `Mandatory` row as one of the alternatives in `ANY_ONE_OF`, and any
one of the group satisfies it. The unit of a figure is fixed by its key. A self-discharge
rate is the one figure that states its own unit, because a rate per month and a rate per
year are both in use, and the two are never converted into each other when stored. The
schema refuses a negative figure, and the type
reads any number, as for every neighbouring figure: a document that validates is one the
type reads. The list of assurances is refused when it is empty or holds one reference
twice, by the schema (`minItems` and `uniqueItems`) and by the type, on construction and on
read. A reference in it states its title as text or leaves it out, so a stored `null` is
refused by the schema and read as absent by the type, and `uniqueItems` cannot tell a
missing title from a `null` one.

**The carbon footprint declaration is one object, `carbonFootprintDeclaration`, and it is
public.** Annex XIII point 1(c) places it in the public tier, and Art. 7(1) has it drawn up
for each battery model per manufacturing plant. Every member is optional and none is
computed from another:

| Path | Art. 7 | Holds |
|---|---|---|
| `carbonFootprintDeclaration.carbonFootprintKgCo2ePerKwh` | (1)(d) | kg CO2e per kWh of the total energy provided over the expected service life; the unit is the key's |
| `carbonFootprintDeclaration.lifeCycleStagesKgCo2ePerKwh.rawMaterialAcquisitionAndPreProcessing`, `.mainProductProduction`, `.distribution`, `.endOfLifeAndRecycling` | (1)(e) | the footprint per stage of Annex II point 4, one member per stage so that a stage cannot be stated twice, each in kg CO2e per kWh |
| `carbonFootprintDeclaration.euDeclarationOfConformityNumber` | (1)(f) | the identification number of the EU declaration of conformity |
| `carbonFootprintDeclaration.publicStudyDocument` | (1)(g) | the public version of the supporting study, a `DocumentReference` |
| `carbonFootprintDeclaration.review.reviewType`, `.reviewDate`, `.verifierName`, `.reportDocument` | n/a | the review of the study: its kind from the closed list of six of the ILCD data format, its day, who carried it out and its report |
| `carbonFootprintDeclaration.backgroundDatabase` | n/a | the background database, free text |
| `carbonFootprintDeclaration.manufacturingPlantIdentifier` | (1)(c), (2) | the plant the declaration is for, as the `ActorIdentifier` a `facility` carries |
| `carbonFootprintDeclaration.performanceClass`, `.performanceClassRulesetId`, `.performanceClassRulesetVersion` | (2) | the performance class of the model at that plant, with the ruleset that produced it |

The class is held per model per plant, because Art. 7(2) has it so, and so it sits beside
the plant's identifier and not once for the model. The plant is held **by value**: the
declaration does not point into the envelope's `facility`, and the two are not compared. A
declaration is for the plant its study covers, which need not be the plant that made this
unit, and a rule that they match would decide that for the operator. A reader that wants to
know whether they are the same plant compares the identifiers. The legacy
`carbonFootprintClass` and its two ruleset keys stay readable and stay barred, as does
`co2ePerUnitKg`, which is per battery unit; the envelope's `co2ePerUnit` is a third figure
and is not touched.

The content table has one row for it, `carbonFootprintDeclaration`, **not applicable** in all
three categories, as the Commission's guidance has the declaration not filled or displayed as
of February 2027 until an implementing act sets its format. The battery plugin reports a
passport that states it, and the publish gate refuses it; a draft may carry it. The schema and
typed model differ in both directions: the schema refuses a negative figure, a blank text and
a key the type does not know, while the type reads those values. A schema-valid GLN with a
wrong check digit is retained as `ActorIdentifier::Gs1Unverified` on read, but its
`validate()` refuses it before a write; the schema cannot compute the check digit (GS1 General
Specifications Standard, Release 26.0, §7.9.1). A wrong GTIN remains refused by
`ProductIdentifier` deserialization; `Passport::from_stored` preserves a schema-valid payload
as `ProductGroupData::Unread` instead of refusing the whole stored passport. A plant named in a
scheme the type does not hold is read as it came and refused by the schema.

**Each voltage can state its own temperature range, and the separate-collection symbol is
stated.** Annex XIII point 1(h) attaches a temperature range to the voltage figures *"when
relevant"*. `minimalVoltageTemperatureRange`, `nominalVoltageTemperatureRange` and
`maximumVoltageTemperatureRange` (all `public`, the same `TemperatureRange`) state one for a single
voltage. A passport of an earlier version may state `voltageTemperatureRange`, one range for all
three. Nothing is derived from it: a voltage with no range of its own is not given the shared one.
`separateCollectionSymbolApplied` (`public`, a boolean) states whether the marking requirement of
Art. 13(4) is met, on the battery or, where the article allows it, on its packaging; absent states
nothing. It is a statement of its own and is never read from `markingInformation`, which holds the
markings as text.

**Helper types:**

- `AsWritten<C>`: a code of a closed list, in the word it was written with, the code or the word an earlier
  version had for it
- `BatteryChemistries`: the chemistries a battery states, each once, as a list of `BatteryChemistry` or as
  the one text of a passport from before v3.0.0, which is written back as it was
- `MaterialComposition { name, weight_pct, cas_number }`
- `CriticalRawMaterial { name, cas_number, weight_grams, country_of_origin }`
- `HazardousSubstance { name, cas_number, concentration_pct }`
- `TemperatureRange { min_c, max_c }`
- `WasteBatteryManagement { end_user_role_in_waste_prevention, … , battery_substances_impact }`: the ten items of
  Art. 74(1) points (a) to (f)
- `DocumentReference { url, media_type, title, integrity, language }`: shared by every product group
- `LocalizedText`: a text keyed by language, never empty, tags in canonical case, shared by every product group
- `DocumentList`: references to the several documents of one data point, never empty and never repeating
- `ChemicalSymbols`: the Art. 13(5) symbols, each at most once, refused on read as in the schema
- `SelfDischargeReading { recorded_at, value, unit }` and `SelfDischargeUnit`: one dated rate and the unit it was
  measured in
- `SelfDischargeRate { value, unit }`: the same without the date, for the rate of the model when new
- `CarbonFootprintDeclaration`, `CarbonFootprintByStage`, `CarbonFootprintReview` and `CarbonFootprintReviewType`: the declaration of Art. 7, its four stages, and the review of its study
- `Histogram { range_unit, value_unit, bins }` and `HistogramBin { lower_bound, upper_bound, value }`: a
  distribution as recorded, refused on read when it has no bin or a negative value;
  `TemperatureHistogram` and `StateOfChargeHistogram` wrap it with the range unit its key fixes

Schemas: `schemas/battery/v{1.0.0, 2.0.0 … 2.12.0, 3.0.0}.json`. Older versions stay registered
so a passport validated against one remains verifiable, and each carries its own
disclosure classes, which stops a reclassification from changing the bytes served for an
already-published passport.

### 4.2 Textile product group (`TextileData`), schema v1.4.0

Source: ESPR Art. 18 (textiles are on the priority list) and the Commission's
*Ecodesign for Sustainable Products and Energy Labelling Working Plan 2025–2030*,
COM(2025) 187, which gives textiles an indicative delegated-act adoption year of 2027. No
delegated act exists yet, so the fields below are provisional (see the manifest's notes).

**Required fields** (5):

| Field | Rust type | JSON name |
|---|---|---|
| `product_identifier` | `ProductIdentifier` | `"productIdentifier"`: a union of the EN 18219:2026 clause 5 schemes. v1.3.0 replaced the mandatory `gtin` with it |
| `fibre_composition` | `Vec<FibreEntry>` | `"fibreComposition"`: must sum to about 100% |
| `country_of_origin` | `String` (ISO 3166-1) | `"countryOfOrigin"` |
| `care_instructions` | `String` | `"careInstructions"`: ISO 3758 or plain text |
| `chemical_compliance_standard` | `String` | `"chemicalComplianceStandard"` |

**Optional fields** (21, listed by hand, so the type in
`crates/dpp-domain/src/product_group/data/textile.rs` and the schema are the authority
if they disagree): `recycled_content_pct`, `carbon_footprint_kg_co2e`,
`water_use_litres`, `microplastic_shedding_mg_per_wash`, `repair_score`,
`durability_score`, `expected_wash_cycles`, `country_of_raw_material_origin`,
`svhc_substances`, `allergens`, `substances_of_concern`, `recyclability_class`,
`end_of_life_instructions`, `reuse_condition`, `prior_use_cycles`,
`disassembly_instructions`, `spare_parts_available`, `product_weight_grams`,
`repair_history_url`, `repair_count`, `pef_score`.

`FibreEntry { fibre: String, pct: f64, country_of_origin: Option<String> }`

Schemas: `schemas/textile/v{1.0.0 … 1.4.0}.json`. Older versions stay registered for the
same reason as battery's.

### 4.3 The rest of the catalog

Every product group has a typed variant and at least one schema. Only `battery` and
`textile` have models deep enough for their own section; the others are listed here.

| Product group | Type | Current schema | Note |
|---|---|---|---|
| `aluminium` | `AluminiumData` | v1.2.0 | Carbon intensity, CBAM-aligned. Intermediate product |
| `construction` | `ConstructionData` | v1.2.0 | CPR (EU) 2024/3110. **Wrong axis:** the CPR defines product *family*, *category* and *type*, and never uses "product group". Re-homing needs CPR Annex VII read first |
| `detergent` | `DetergentData` | v1.2.0 | Reg. (EU) 2026/405. Surfactant bands per its Annex V |
| `electronics` | `ElectronicsData` | v1.6.0 | Narrowed to the four device types Reg. (EU) 2023/1670 Art. 1(1) lists. **No passport obligation:** its instruments are displaced to EPREL |
| `furniture` | `FurnitureData` | v1.3.0 | v1.2.0 drops `mattress` from `productType`; v1.1.0 is kept for stored documents |
| `mattress` | `MattressData` | v1.1.0 | Split out of furniture: the working plan makes mattresses a **separate** product group. Fields are furniture's minus `productType`, with **nothing added**: no delegated act exists, so any mattress-specific field would be invented |
| `steel` | `SteelData` | v1.2.0 | CBAM-aligned. Intermediate product; the earliest indicative act of any group |
| `toy` | `ToyData` | v1.2.0 | Reg. (EU) 2025/2509 |
| `tyre` | `TyreData` | v1.1.0 | |

`ProductGroupData::Other` keeps the tag and payload of a product group this build has no
typed variant for, verbatim, so an unknown group round-trips instead of being dropped.

### 4.4 Unsold goods is a duty over every product group

ESPR Arts. 24 and 25, Annex VII. Art. 24 reaches discarded unsold consumer products
generally, and only Art. 25's destruction ban is limited to the products of Annex VII, so
this is a **horizontal obligation on an operator over a financial year**, layered over
every product group, not a product placed on the market and not a product group of its
own. It was once held in a product-group slot, with a signed passport of its own and a
plugin borrowed from textile; that made a sibling of what is a duty over all of them. It
is `dpp_domain::unsold_goods` now: no `ProductGroup` variant, no catalog manifest, no
passport, and a schema family of its own under `crates/dpp-domain/document-schemas/`
(key `unsold-goods`, validated through `unsold_goods::document_schemas()`).

The instruments that carry the duty, `unsold-goods-format-2026-2` and
`unsold-goods-derogations-2026-296`, are bound to no product group and carry
`PassportObligation::NotRequired`: the duty is real and binding today, and there is no
passport anywhere in Arts. 24 and 25.

Two acts govern it, both adopted 9 February 2026, and `UnsoldGoodsReport` is built to
them (schema v2.1.0):

- **Commission Implementing Regulation (EU) 2026/2** (CELEX `32026R0002`), under
  Art. 24(3). Art. 2(1) binds the disclosure to the format in its **Annex I**, and Art. 3
  delimits categories by **CN code**, first two digits (four for the products of its
  Annex II).
- **Commission Delegated Regulation (EU) 2026/296** (CELEX `32026R0296`), under
  Art. 25(5): the **closed list of ten derogations**, points (a) to (j). Annex I note (h)
  of 2026/2 makes it the reason vocabulary, so the two interlock.

The shape is Annex I's: an `entity` header (name, EUID or other identifier, standalone or
consolidated with its undertakings listed), a `financialYear` with both endpoints, a
repeating body of `lines`, and the two narrative rows `measuresTaken` and
`measuresPlanned`. Each line carries its CN categories (plural, because note (f) allows
several where items sold together count as one unit), a description, unit and weight
quantities each flagged `estimated` or not, a packaging-included flag, an optional
`reason`, and a `treatment` split.

Four points that are easy to get wrong:

- **A line's `reason` is optional.** Note (h) asks for it "where applicable", and the
  derogations except only the destruction of Annex VII products from the Art. 25(1)
  prohibition. A discard of anything else, or of an Annex VII product for the sole purpose
  of preparing it for reuse (ESPR Art. 2(34)), has no point to cite, and v2.0.0 required
  one anyway. v2.1.0 does not; `reasonDetail` can still say why.

- **Total destruction is derived, never stored.** Note (i) defines it as recycling plus
  other recovery plus disposal. Preparing for reuse and unknown sit outside it, which is
  not the intuitive reading. `WasteTreatmentSplit::total_destruction_pct` computes it; the
  wire has no such field.
- **`unknown` is an answer, not a gap.** Note (i) provides it for the share whose
  treatment could not be obtained from the waste treatment operator, so a well-formed
  split totals exactly 100 with nothing left over.
- **`CnCategory` is not `CommodityCode`.** Two digits or four, against six, eight or ten.
  A product's own classification is a different level of the same nomenclature, and
  substituting it files a whole chapter's goods under one article.

**What the disclosure summarises is a separate model.** `UnsoldGoodsReport` is the yearly
table; `dpp_domain::unsold_goods` models each discard in it (`DiscardRecord`), the
documents the acts have an operator keep for one (`EvidenceKind`, per derogation point
under Del. Reg. (EU) 2026/296 Art. 3, plus the delivery and reception documentation of
ESPR Art. 24(2) and Impl. Reg. (EU) 2026/2 Art. 4), how long (`KeepUntil`: the later of
five years after the discard and five years after the disclosure covering it, with that
disclosure `Pending`, `MadeOn` a date, or `NotOwed`) and `aggregate`, which turns a
financial year's records into the lines of the table. A line takes the discloser's
wording (`LineDescriptions`, sent as a list of `LineDescription`, which has its own schema,
`line-descriptions` v1.0.0) and is keyed by the record's `reason_label`, a short label
the operator keeps, not a sentence per record. Whether any of it binds an operator
depends on its size: `EnterpriseSize::is_exempt_on` follows ESPR Arts. 24(1) and 25(1),
which both leave out micro and small enterprises and reach medium-sized ones from
19 July 2030, and an exempt operator is required to show nothing. A record offered for
storage is held to the `discard-record` schema (in `document_schemas()` beside the
disclosure's); the type reads a malformed one back all the same, so it can be reported.
The records know what is required and never what is held; storing them and their
documents is a host's concern.

**Checking a disclosure the way an authority verifies it.** Impl. Reg. (EU) 2026/2
Art. 5(1) has a competent national authority apply the principles and procedure of its
Annex III. Two of its checks can be run before publishing, and both report and never
refuse:

- *Derogations.* Annex III presumes a derogation applicable when the documentation Del. Reg.
  (EU) 2026/296 Art. 3 lists is made available and complies with its requirements. The
  check covers the kinds of document a record holds, not whether each held document
  complies. `derogations_missing_documents` takes a year's records and the kinds of
  document each holds, and lists the lines of the table, as `aggregate` makes them, that
  cite a derogation while some record lacks one of those documents. It reuses
  `DiscardRecord::missing_evidence` and adds nothing to the record.
- *Number and weight.* Annex III compares the disclosed number or weight with the number
  calculated from the delivery documentation, and treats a difference of less than 10 % of
  the disclosed number as compliance. `DeliveryFigure` is what one such document states, a
  number of units, a weight in grams, or both, each optional; it sits beside the document and
  not in the record, because one delivery note can cover several discards and one discard
  can rest on several notes, and it has its own schema, `delivery-figure` v1.0.0.
  `compare_deliveries` takes the disclosed totals (`DisclosedTotals`) and a year's documents
  and reports the units difference and the weight difference separately, each as a share of
  the disclosed figure and against the 10 %, because the act does not say how weight is
  measured against it. Each document counts once however many records cite it, by an
  identifier the caller chooses (the evidence model holds no content hash, so a host that
  keeps the files should use one); a document that states no figure is counted apart and is
  never added as zero.

The third check compares the disclosed waste treatment operation with the operations the
receiving waste treatment operator carried out. The `TreatmentStatement` document the record
already requires is evidence for that comparison; this module does not make the comparison.
Annex III's risk criteria, a high share of unknown treatment and numbers unusually low
against peers or earlier years, set no threshold, so neither is a rule here.

**There is no v1.0.0.** It predated both acts and nothing could carry a document forward
from it: a financial year cannot be derived from `"2026-Q2"`, a CN code cannot be
derived from `"apparel"`, a six-way split cannot be derived from one destination, and its
reason list shared no member with the Art. 2 derogations (two of its reasons named
commercial circumstances that are not derogations at all). A lens would have had to
invent every one of those, so the version was removed rather than migrated. That was
safe only because nothing was ever stored under it.

---

## 5. Audit log (a host concern)

Audit logging (who changed what, when and why) is not part of the core domain. A host
records state transitions in an append-only audit log of its own. The core
domain enforces lifecycle rules and retention locks but does not define audit storage.

---

## 6. Signatures on a published passport

On publish, the passport is serialised to canonical JSON (RFC 8785) and signed with the
operator's configured key as a compact JWS. The JWS `alg` is the algorithm bound to that
key. The result is one signature over the full
passport, one over the public view and one per further view, each over a different view,
so none can stand in for another:

| Field | Signs |
|---|---|
| `jws_signature` | The full passport |
| `public_jws_signature` | The public projection, after disclosure filtering |
| `disclosure_signatures` | One projection per disclosure set, keyed by disclosure set |

The protected header names the algorithm and the verification method. The `kid` is the
DID URL of the key, using its RFC 7638 thumbprint, so a verifier resolves the operator's
`did:web` document and picks the key without guessing:

```json
{
  "alg": "EdDSA",
  "kid": "did:web:manufacturer.example.com#urn:ietf:params:oauth:jwk-thumbprint:sha-256:<thumbprint>"
}
```

This header shows the Ed25519 case; the protected `alg` changes with the key (ES256,
ES384 or ES512 for P-256, P-384 or P-521).

The stored signatures are plain compact JWS over the passport JSON, not JAdES or
Verifiable Credentials.
`dpp-vc` can additionally express a passport as a W3C Verifiable Credential
(`PassportCredential`), or as an SD-JWT VC that lets a holder present part of it, as
separate artefacts. The SD-JWT VC leaves out the stored signatures and the seal, because
a signature contains the text it signs, hidden fields included. [IDENTITY.md](IDENTITY.md) describes keys, `did:web` and
credentials.

---

## 7. Schema versioning

Schemas follow semver. The `VersionedSchemaRegistry` in `dpp-domain` holds every
embedded schema and supports runtime registration through `register()` and
`register_or_replace()`.

| Version bump | Change type | Backward compatible |
|---|---|---|
| Patch (`1.0.x`) | Not used: a wrong field description is corrected in place, and nothing else of a published version changes | Yes |
| Minor (`1.x.0`) | New optional fields; provisional to strict | Yes |
| Major (`x.0.0`) | Field renamed, type changed or removed | No |

The registered list is `crates/dpp-domain/src/schemas/embedded.rs`, and it is the only
place worth reading for what exists. Every registered version is reachable at runtime,
and a passport is validated against the version it declares, not the newest.
[SCHEMA-CHANGES.md](SCHEMA-CHANGES.md) lists what each version changed.

No count is written here on purpose. This paragraph used to open "28 embedded versions
across 11 product groups", which was wrong within a day of `mattress` landing.
