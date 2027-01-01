# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/) under
the pre-1.0 conventions in [VERSIONING.md](docs/governance/VERSIONING.md): a
**minor** bump may contain breaking changes, each listed below under a
**Breaking** heading with a migration note.

This file was started retroactively on 2026-07-03 at v0.4.0; entries for
0.1.0–0.3.0 are reconstructed from git history.

## [Unreleased]

### Breaking

- **Battery schema v3.0.0 follows release 2.0.0 of the Commission's battery passport model.** It is the
  current version for new battery passports.

  | | v2.12.0 | v3.0.0 |
  |---|---|---|
  | `batteryChemistry` | one text, `"LFP"` | a list, `["lithiumIonLFP"]`, with the Commission's code for a chemistry on its list and text for any other |
  | `batteryStatus` | `"re-used"` | `"reused"`, the other four are the same |
  | `chemicalSymbols` | `"cadmium"`, `"lead"` | `"cadmiumSymbol"`, `"leadSymbol"` |
  | The units of a histogram | `"celsius"`, `"hours"` | `"degreeCelsius"`, `"hour"` |
  | `name` of a critical raw material | any text | the Commission's code, `"cokingCoal"`. Another text is refused when the passport is written |
  | `euDeclarationOfConformityDocument` | one document | `euDeclarationsOfConformity`, a list |
  | `integrity` of the documents on conformity, dismantling, spare parts, safety and tests | optional | required, `sha256` |
  | `remainingCapacityPct`, `selfDischargeRatePctPerMonth` in `stateOfHealth` | required | optional, a new battery has none yet |
  | `sohMethodology` | `restricted` | `individual`, so its purchaser reads it and an authority does not |
  | `initialSelfDischargeRate` | `restricted` | `public` |
  | The rest of Annex XIII point 2 | `restricted` | `composition`, `parts`, `dismantling` or `safety`, for the same readers |

  These superseded keys are gone: `batteryPassportNumber`, `disassemblyInstructionsUrl`,
  `euDeclarationOfConformity`, `expectedLifetimeReferenceTest`, `hazardSymbol`, `internalResistanceMohm`,
  `markingInformation`, `notInUseTemperatureReferenceTest`, `roundTripEfficiencyPct`, `safetyMeasures`,
  `stateOfHealthPct`, `testReportResults`, `usableExtinguishingAgent`, `voltageTemperatureRange`,
  `wasteBatteryInformation` and `usageHistory.negativeEvents`. A first publish also refuses
  `separateCollectionSymbolApplied: false`, because Article 13(4) exempts no battery from the symbol.

  A passport stored under v2.7.0 or later reads as before and is written back letter for letter, so its
  signatures still fit. The `gtin` of an older one is converted when it is read, as it was before.
  A build before this one refuses a v3.0.0 passport. In Rust, `battery_chemistry`
  is a `BatteryChemistries`, and `BatteryChemistry` has `Lmo`, `LithiumMetal` and `SodiumIon`, has no
  `SolidState`, and has `code()` in place of `wire_str()`. `state_of_health_pct` is an `Option<Option<f64>>`,
  because the `null` that was always written is signed too. `battery_status`, `hazard_symbol` and the
  entries of `ChemicalSymbols` are an `AsWritten`, which reads the code and the earlier word and writes back
  the one it read: `BatteryStatus::ReUsed.into()` makes one, and `value()` gives the status. For a passport
  that declares an earlier version, `AsWritten::earlier` and `Histogram::in_earlier_words` give its words.
  The materials are in `dpp_rules::batteries::critical_raw_material`. The two values of `StateOfHealth` are options.
  The functions of `dpp_rules::batteries::recycled_content` that take a chemistry take a list of them.
  **Migration:** write new battery passports as v3.0.0. A draft of an earlier version is not converted.
  A battery that owes a passport cannot be published with one, because it has no
  `euDeclarationsOfConformity`, so it has to be written again. (#854, #996, #997)

- **A new battery may leave its state of health and its use without a value, and a used one owes them.** This
  is version 5 of the Commission's guidance (23 December 2026). A battery is new when its `batteryStatus` is
  `original` and nothing in its data shows a use: a cycle, an event, a reading, a throughput, or a date of
  putting into service that is not the placing date.

  | At the first publish | Before | Now |
  |---|---|---|
  | New EV or LMT battery without a state of health | refused | accepted, and the battery plugin says what is not yet available |
  | Used battery without its number of cycles, negative events, temperatures or state of charge | accepted | refused |
  | A state of health with the list of another category | accepted | refused |

  In `dpp_rules::batteries::passport_content` the two blocks have a row for each value. `BatteryFacts` has a
  `battery_use`, `MissingFact` a `Status`, and `Requirement` a `NotYetAvailable`. An empty list of readings
  states nothing. **Migration:** match the two new variants, and take `battery_use` from
  `BatteryData::content_facts`. The findings of the plugin have a new code,
  `battery.annex_xiii.not_yet_available`, which announces no refusal. (#854, #998)

  The limit below which an operator owes no due diligence is EUR 200 million of turnover, where it was 40
  (Regulation (EU) 2026/2835, in force from 18 January 2027). The texts and the citation on the obligation
  calendar say so. No rule changes: the operator declares the side it is on, and the passport carries the
  report's address from 18 August 2028, which is now the date of Article 52(3) itself.

- **`validate_passport` holds a passport to the schema version it declares, not to the current one.** A
  v2.12.0 draft can so still be edited, and a published v2.12.0 passport can change its status. Its content
  stays frozen, and a correction needs a new passport. One so old that the read converts its data, from a
  `gtin` to a `productIdentifier` for example, is held to the form it was converted to, within the same
  major version. An unknown version is held to the current one as before.
  `check_personal_data` asks for a statement on every field that a version from the declared one to the
  current one marks. (#854, #996)

- **`Passport::from_stored` converts an old document only as far as it has to.** It stops at the first
  version the types can read, where it went on to the newest one. The conversion to battery v3.0.0 drops the
  superseded keys, and a stored read must not. So it never uses a lens marked `lossy`, and a passport that
  only such a lens would make readable stays whole, as `ProductGroupData::Unread`.
  `LensRegistry::upcasts_str_toward` gives each version in turn. (#854, #996)

- **Who reads what in a battery passport follows Article 77(2) of the Battery Regulation.** Every
  credential that was not an authority's opened points 2 and 4 of Annex XIII together, a distributor's
  and a `Custom` role's included, and customs read points 2 and 3. Now repairers, remanufacturers,
  preparers for re-use and recyclers read point 2, the purchaser and whoever acts for them read point 4,
  and notified bodies and market surveillance authorities read points 2 and 3. A distributor, customs and
  a `Custom` role read what everybody reads. This holds for stored passports too. The roles that
  existed read every other product group as before.
  `ProductGroup::classes_for` turns a role into the classes it reads. `VerificationResult::Valid` has the
  role and no `audience`, and `Audience::may_see`, `disclosure_set` and `disclosure_key` are gone.
  `Audience` stays for one question: which issuers may attest a role. `CredentialRole` moves to
  `dpp-domain`, `dpp-vc` still exports it, and it is `#[non_exhaustive]`. A schema that puts one field in
  both `restricted` and `individual` is refused, because the two no longer share a reader. So is one that
  gives a field one of these classes and the name of a passport field with the other, `serialNumber` for
  example. No embedded schema does either. **Migration:** for a reader with a credential, take
  `passport.product_group.classes_for(&role)`. For batteries, sign the views `public+restricted`,
  `public+individual` and `public+restricted+conformity`. The view `public+restricted+individual` has no
  reader there any more. A battery passport published before has no signature over the first two.
  `disclosureSignatures` may be written after publishing, so sign them for stored passports as well. Until
  then such a reader gets a view without a proof. (#991)

- **An access credential can name the passports it is for, and a purchaser's must.** A purchaser may read
  the data on the battery they bought and on no other. `DppCredentialSubject` has a new `passports`, written
  as `urn:uuid:` IRIs. A credential that names some is `OutOfScope` for every other passport. One that names
  none covers all of its groups and categories as before, but with the role `Purchaser` or
  `PurchaserRepresentative` it opens nothing. The four `verify_credential_*` functions of
  `dpp_vc::credential` take a new `passport_ids: &[PassportId]`, before `now`: the passport that is asked
  for, by its own id and by the ids of those it replaces. **Migration:** pass the passport's `id` and the
  chain of its `supersedes_id`. Set `passports: vec![]` for a role that is not limited to some. A build
  before this one does not know `passports`, so it takes a repairer's credential that names some for one
  without a limit. (#991)

- **Our terms, link relations and schemas stand at one permanent address.** They named two hosts that never
  existed, `schema.odal-node.io` and `ref.odal-node.io`.

  | | Before | Now |
  |---|---|---|
  | JSON-LD terms, `OWN_JSONLD_NAMESPACE` | `https://schema.odal-node.io/dpp#` | `https://w3id.org/odal-node/dpp#` |
  | The `$id` of a schema | `https://schema.odal-node.io/dpp/<name>-v<version>.json` | `https://w3id.org/odal-node/schema/<name>/<version>` |
  | `predecessor`, `successor`, `hasComponent`, `isComponentOf` | `https://ref.odal-node.io/voc/` | `https://w3id.org/odal-node/dpp#` |

  So each term expands to another IRI. A credential issued before still verifies: its context travels inside
  it, and the signature covers the JSON. What a schema version accepts and shows is unchanged.
  `Gs1LinkType::parse` reads an old link relation as `Custom`. **Migration:** replace the old addresses in
  stored RDF, and in whatever keeps a schema by its `$id`. The names `Gs1LinkType` is serialised under did not
  change. (#795, #993)

- **`lintResult` is in no view and no SD-JWT credential.** It is the operator's own note on how plausible
  their data looks, and every repairer and authority received it. It may also be written again after
  publishing, and a signed view that held it no longer matched the passport then. `redact_passport` and
  `without_revealing_details` leave it out. A view signed before keeps it, and `filter_by_classes` leaves
  such a view as it is. **Migration:** read it from the stored passport. (#989)

- **A view is made for a set of classes, not for an audience.** The new `DisclosureSet` holds the public
  class and what it is given.

  | Before | Now |
  |---|---|
  | `redact_passport(passport, audience)` | `redact_passport(passport, classes)` |
  | `filter_by_audience`, `filter_by_audience_in_scope` | `filter_by_classes`, `filter_by_classes_in_scope` |
  | `build_aas_from_passport(.., audience)`, `build_aas_environment(.., audience)` | the same names, with `classes` |
  | `PolicyDecision::audience` | `PolicyDecision::classes` |
  | `ResolutionRequest::audience: Option<Audience>` | `ResolutionRequest::classes: DisclosureSet` |
  | `disclosure_key(&classes)` | `DisclosureSet::of(&classes).key()` |

  **Migration:** pass `DisclosureSet::PUBLIC` for an anonymous reader and the set of the proven role for any
  other. The names views are signed under are made as before. (#990)

- **The Commission battery document states `digitalProductPassportId` as `urn:uuid:` and the id.**
  `project_battery` wrote the bare UUID. It now takes the id, the level and the content
  specifications from the passport header, and the id is the IRI a passport's credential and JSON-LD
  form already carry. Nothing else in its output changes. **Migration:** read this member as
  `urn:uuid:` and the UUID. (#871)

- **A key store from before 0.1.0 is no longer read.** Its private keys are encrypted under a bare SHA-256 of
  the passphrase, with no salt and no cost, so whoever had a copy of the file could try passphrases at full
  speed. `KeyStore::open_and_migrate` read one in order to upgrade it. Both doors now refuse a file that does
  not name Argon2id, with the new `KeyStoreTooOld`, and leave it as it is. `UpgradeNeeded::LegacyKdf` is gone.
  Every store written since 0.1.0 opens or upgrades as before. **Migration:** open such a store once with
  `dpp-crypto` 0.26, through `KeyStore::open_and_migrate`, before you take this release. (#988)

### Added

- **Point 2 of Annex XIII has a class for each of its letters.** `Disclosure::Composition`, `Parts`,
  `Dismantling` and `Safety`, written `composition`, `parts`, `dismantling` and `safety` in `x-disclosure`.
  `Restricted` is the whole of point 2: whoever reads it reads all four, and the name of such a view stays
  `public+restricted`. So the readers of today read what they did, and an act that gives a reader some of
  the letters changes one table. That holds for a passport whose schema version names the four classes: an
  earlier version has one class for the whole point, and such a reader sees nothing of it there. A field
  that a schema puts in two of the four is `Restricted`. (#854, #995)

- **A battery's purchaser has a role.** `CredentialRole::Purchaser` and
  `CredentialRole::PurchaserRepresentative`, written `purchaser` and `purchaser_representative`, read the
  data on the individual battery they bought. No act of another product group names a purchaser yet, so
  there they read what everybody reads. A build before this one refuses a credential with either role.
  (#991)

- **A passport has an EN 18223 header.** `PassportHeader::from_passport` builds the attributes of
  EN 18223:2026 Table 1 from a `Passport`: `digitalProductPassportId`, `uniqueProductIdentifier`,
  `granularity`, `dppSchemaVersion`, `dppStatus`, `lastUpdated`, `economicOperatorId`, `facilityId`
  and `contentSpecificationIds`. A mandatory value the passport does not hold is a
  `PassportHeaderError` that names the member, and so is a data carrier link that does not name the
  passport's GTIN at the header's level. A draft has no header. `dppSchemaVersion` names a
  reference standard, so the caller states it. The new `ActorIdentifier::to_text` writes an operator
  or facility identifier as `0199:…` or `(417)…`. `passport_iri` moves to `dpp-domain`, and `dpp-vc`
  still exports it. The JSON-LD context defines every member. No conformance to EN 18223 is claimed:
  the clauses that define its JSON have not been read. (#871)

### Fixed

- **The list of schema changes shows a changed code and a change inside a definition.** `diff_schemas`
  compares the values of a list, a fixed value and what a `$ref` points to, so
  `docs/architecture/SCHEMA-CHANGES.md` no longer leaves out that `cadmium` became `cadmiumSymbol` or
  `celsius` `degreeCelsius`. What changed inside a `oneOf` is still not listed, and the page says so. (#999)

## [0.26.0] - 2026-12-29

### Breaking

- **A link in the product data has to be a web address.** `validate_passport` and
  `validate_product_group_data` accepted any text there, `javascript:` included, which a page that offers it as
  a link has its reader run. They refuse what does not begin with `http://` or `https://`, has no host or is
  not printable ASCII, in `dueDiligenceUrl` of batteries, `repairManualUrl` and `disassemblyInstructionsUrl` of
  electronics, `disassemblyInstructionsUrl` of furniture and mattresses and `epdUrl` of construction products.
  `disassemblyInstructionsUrl` of batteries and `repairHistoryUrl` of textiles may also hold a text, as their
  schemas say: there only what begins as an address has to be such a one. This looks at the form and is no
  full check of a URL. A blank text still states nothing, and a stored passport still reads.
  **Migration:** write the whole address, the host in its ASCII form (`xn--…`) and other characters
  percent-encoded. Nothing is converted for you. (#977)

- **A transfer is in a chain once.** A product that came back to an operator could be handed over again with
  that operator's old, signed record. `TransferChain` refuses a `transfer_id` it already holds, on append and
  on read, with the new `TransferError::RepeatedTransfer`. **Migration:** give every new transfer an id of its
  own. A stored chain that repeats one no longer reads: keep it as evidence and find out which hand-over took
  place. Do not write another id into a signed record, because the signatures cover it. (#977)

- **Nothing opens the retention lock.** `RETENTION_MUTABLE_FIELDS` named `retentionLocked`, so a write to a
  locked record could open it, and every other field with it. It is no longer there. The write that publishes
  sets the lock before the list counts. **Migration:** a store that repeats the list takes the name out. (#977)

- **A field that nobody classified is shown to nobody.** `filter_by_audience` and `sd_jwt_vc::issue` gave
  every reader a member of `productGroupData` that no rule of the policy names. Both leave it out now, for
  every audience, as `redact_passport` already did, and with it what `personalData` states about the member.
  A class on something inside a member is not one on the member. What stands below a classified field goes
  where that field goes. No view of a valid passport changes, because every schema of this crate classifies
  all of its fields. **Migration:** in a schema of your own, give every property at the top an
  `x-disclosure`. (#976)

- **A schema with a class that cannot be read is refused.** `ProductGroupAccessPolicy::from_schema` read past
  a misspelt `x-disclosure`, so one wrong letter made a restricted field public. It answers `None` now, as
  for any schema it cannot read in full. So it does for a class that has no field to go by, for a schema that
  states no class at all, and for two spellings of one name where one is `conformity` and the other
  `individual`: which of them held was left to chance. A class on a property's `items`, on the target of its
  `$ref` or in a branch was ignored. It counts for the property, and the strictest one holds. The policy of
  every schema of this crate is the same as before. **Migration:** correct the classes of the
  schema. (#976)

- **`dpp-registry` follows the Commission's guides on registry access.** Published on 18 December 2026
  beside the OpenAPI documents, they say what those leave open. A token is obtained at `TOKEN_PATH`,
  which is `Published` now, with a JWT that a service account signs with its own key, and never with a
  shared secret. `RegistryEndpoint` loses `mtls_required`: `production()` set it, and no published
  document asks for mutual TLS. `MAX_SUBMISSION_BYTES` is 10 MB, the limit of the API, where it was the
  1 GB of the web interface's file upload, and `fits_file_limit` is `fits_body_limit`. **Migration:**
  leave the field out and use the new name. A stored endpoint that has the member is still read. (#943)

- **One type names the service provider of a back-up copy.** `dpp_registry::ServiceProviderReference`
  is gone. `RegistrationPayload` holds the `ServiceProviderRef` that `RegistrationRequest` holds, so
  nobody copies four fields from one to the other. The JSON is unchanged, and so is what is refused.
  **Migration:** use `dpp_domain::ports::registry_sync::ServiceProviderRef`, and call
  `dpp_registry::validate_service_provider(&provider)` where you called `provider.validate()`. (#924)

- **A verification method that gives its key twice resolves to nothing.** With both a `publicKeyJwk`
  and a `publicKeyMultibase`, `resolve_verification_key` read the first and ignored the second, so two
  verifiers could take two keys from one document. Controlled Identifiers v1.0 §2.2.1 forbids it, also
  when the two agree. **Migration:** publish one of them. `build_did_document` always has. (#906)

- **What a plausibility lint reports is in `dpp_domain::plausibility`.** `LintResult`, `LintFinding`
  and `LintSeverity` were in `lint`, the module that reads a passport's data and judges it, so the
  passport imported that module to hold its own `lint_result`. The values have a module of their own
  now, below the passport. The JSON is unchanged, and so are the exports at the crate root.
  **Migration:** import the three from `dpp_domain` or from `dpp_domain::plausibility`, and call
  `dpp_domain::run_lint_pack(&data)` where you called `LintResult::compute(&data)`. (#905)

- **Two names that each stood for two types stand for one.** `dpp_domain::unsold_goods::Disclosure`,
  where the disclosure of a discard stands, is `DisclosureState`; `Disclosure` is the class that says
  who may read a field. `dpp_calc::repairability::RepairabilityClass`, the band of the simplified
  heuristic, is `RepairabilityBand`; `repairability_index::RepairabilityClass` is the class of
  Regulation (EU) 2023/1669. The JSON of both is unchanged, and the result's field is still `class`.
  **Migration:** rename at the import. (#905)

- **A registration carries the category a battery is registered under.** The registry takes a battery
  only with its sub-group, and nothing on `RegistrationRequest` said which one it was, so no adapter
  could register a battery. The request gains `category_in_group`, the wire value of the group's own
  category (`ev`, `lmt`, `industrial`), and `dpp_registry::registry_product_sub_group` gives the
  registry's code for it. `IND` is assumed: the published examples show the other two. A portable or a
  starting battery has no code. A request stored before this reads with `None`. **Migration:** a struct
  literal adds `category_in_group: None`. (#904)

- **`StatusResponse` is `RegistrationDetails`, the registry's own record.** What `GET /dpp/records/{uri}`
  answers has neither a `registryId` nor an `updatedAt`, both of which the type required, so it could
  read no published record. The new one is `DPPRegistrationDetails` of the *DPP Registry Service API*
  2.0.0. **Migration:** `registry_id` is `unique_registration_identifier`, `updated_at` is
  `last_updated`, and there is no `message`. (#904)

- **A battery's chemistry and a textile's fibre need a name that is not blank.** A single space met the
  schema's minimum length, so the data read as valid and the group's plugin then refused it. Both are
  now refused when the data is validated. A stored or fetched passport still reads as it did.
  **Migration:** name the chemistry and each fibre before validating. (#904)

- **What belongs to one product group is in that group's own file.** Shared modules held rules of the
  battery, the textile and others side by side, so a change for one group touched a file that all of
  them depend on. Each group now answers for itself through `ProductGroupPayload`, and shared code only
  asks. The trait gains two required methods: `cross_field_errors`, the rules between fields that a
  schema cannot state, and `mandatory_content`, what the group's act has a passport state before its
  first publish, as a `MandatoryContent`. Neither has a default. **Migration:** an implementation
  outside this crate adds both; `Vec::new()` and `None` say that there is nothing to check. These
  paths move, and the crate-root exports of `dpp-domain` stay where they were:

  | Before | Now |
  |---|---|
  | `dpp_domain::validation::rules::validate_battery_operating_temp` | `dpp_domain::validate_battery_operating_temp` |
  | `dpp_domain::validation::rules::battery_recycled_chemistry_conflicts` | `dpp_domain::battery_recycled_chemistry_conflicts` |
  | `dpp_domain::validation::rules::validate_fibre_composition` | `dpp_domain::validate_fibre_composition` |
  | `dpp_domain::validation::rules::validate_surfactants` | `dpp_domain::validate_surfactants` |
  | `dpp_domain::validation::rules::validate_svhc_substances` | `dpp_domain::validate_svhc_substances` |
  | `dpp_domain::validation::rules::unsold_goods_annex_vii_heading` | `dpp_domain::unsold_goods_annex_vii_heading` |
  | `dpp_domain::validation::rules::unsold_goods_cn_depth_is_correct` | `dpp_domain::unsold_goods_cn_depth_is_correct` |
  | `dpp_rules::batteries::schedule` | `dpp_rules::common::schedule` |
  | `dpp_aas::semantic_ids::BATTERY_TECHNICAL_DATA` and the nine other templates of a group | `dpp_aas::product_group_submodel_template("battery")`, its `semantic_id` |

  The same functions are gone from `dpp_domain::validation` itself. (#888)

- **`ProductionRoute` is two types, `SteelProductionRoute` and `AluminiumProductionRoute`.** One enum
  held the routes of both metals, so a steel passport could state `primary`. The JSON values are
  unchanged. A route of the other metal, which no schema version ever allowed, reads as `Other`.
  **Migration:** use the type of the metal. (#888)

- **`product_group_calculator_map` returns an iterator.** Each product group lists its own
  calculators, and the map joins the lists. **Migration:** drop the `.iter()`. The iterator goes
  through the entries once, so call the function again for a second pass, and collect it for a length
  or an index. (#889)

- **A country that does not exist is refused in every product group's data.** `ZZ` is two capital
  letters, which is all a schema asks for, so a passport with that country of origin passed
  validation while the group's plugin refused it. `countryOfOrigin`, and a textile's
  `countryOfRawMaterialOrigin`, must be an ISO 3166-1 alpha-2 code. **Migration:** correct the code
  in the draft. (#888)

- **The repairability class is that of the index itself, and not of one rounded to two decimals.**
  Annex IV point 5 of Regulation (EU) 2023/1669 gives a formula and no rounding, and Annex II Table 4
  sorts its result, so an index of 3.996 is class B. It was class A: the calculator rounded first, and
  named a point 5.4 the act does not have. The index is added up in whole numbers, so a value a class
  begins at is on the right side of it. Fasteners, software updates and repair information accept 1, 3
  and 5 only, the scores the act gives them. `repairability_index::calculate` takes an
  `AssessmentClock`, refuses a date before the act applies, and returns a `receipt` as the other
  calculators do. `RepairabilityIndexResult` no longer implements `PartialEq`, since its receipt
  does not. **Migration:** pass the clock, round the index where it is shown, and compare the
  members you mean. (#887)

- **A battery chemistry this build does not know keeps its name.** `BatteryChemistry::Other` holds the
  declared text, so `wire_str` returns a `&str` borrowed from the value, where it returned a
  `&'static str`, and is no longer `const`. Until now the text was lost, and the passport was
  written back as `Other`. `ProjectionError::UnmappedChemistry` names it in `code`. **Migration:** match
  on `Other(_)`. (#887)

- **A JAdES signature cannot be assembled from an empty signature value.** A signing service that
  answered with nothing left `header.payload.` with the type of a signature. `PreparedJades::assemble`
  returns a `Result`, and takes `&self`, so a refusal costs nothing. It and
  `assemble_with_unprotected_header` return the new `JadesAssemblyError`. **Migration:** handle the
  error. (#902)

- **A number that is infinite or not a number is refused.** JSON has no such number, so it was written
  as `null`, and validation took the field for one left out. `Passport::validate` names those of the
  passport's own members, `validate_product_group_data` those of the product data, and
  `validate_passport` both. Data that arrives as JSON cannot hold one, so this meets only a program that
  computes its figures. An infinite capacity is above 2 kWh for Art. 8 of Regulation (EU) 2023/1542 too,
  as it was for the passport. **Migration:** state a finite number, or leave the field out where it is
  optional. (#902)

- **A date in the AAS export has the type of a date.** Every one was `xs:string`, which a reader cannot
  tell from text. A calendar date is `xs:date` and an instant `xs:dateTime`, and the values are
  unchanged. `AasDataType` gains `Date`. **Migration:** match on the new variant, and expect the types
  of `manufacturingDate`, `placedOnMarketDate`, `putIntoServiceDate`, `recordedAt`,
  `firmwareUpdateUntil`, `financialYearStart` and `financialYearEnd`. (#902)

- **A selective disclosure cannot hide a member under a reserved name.** `sd_jwt::conceal_elements`
  returns a `Result`. It refuses an element that reads as a placeholder, and `conceal` a member named
  `_sd`, `_sd_alg` or `...`. A holder would have received a credential that no verifier reads. An
  SD-JWT VC refuses the same as `SdJwtVcError::ReservedMember`. **Migration:** handle the error. (#886)

- **An access credential that states `exp`, `nbf` or `aud` beside its credential is refused.** Those
  claims were read past, so a token that had expired by its own claim opened a passport. The refusal
  is `AuthenticationFailure::UnevaluatedClaim`. **Migration:** state the period in the credential's
  `validFrom` and `validUntil`, as `sign_access_credential` does. (#886)

- **A surfactant declared not to be biodegradable no longer stops a detergent's passport.**
  Regulation (EU) 2026/405 exempts active substances used as disinfectants (Art. 4(2)), and publishing
  refused them all, citing an article about authorised representatives. `SurfactantInput` has no
  `biodegradable` any more. **Migration:** leave it out; the plugin still warns. (#887)

- **An identifier that states one application identifier twice with two values is refused.**
  `DigitalLinkError::ConflictingValues` names both, and a value stated twice alike is read once. An
  optional part of a value is there whole or not at all, and an IPv4 address in front of `::` is no
  address. (#886)

- **The error for an unknown product group is at `/productGroup`.** `validate_raw_product_group_data`
  named `/product_group`, a member no document has. **Migration:** match the new pointer. (#887)

- **The passport's `productGroup` has to be that of its data at the first publish.** A battery could be
  published as a textile. The refusal names `/productGroup`. (#887)

- **`AssetIdentity::Named` refuses more names and lengths.** `passportId`, `serialId` and `batchId` are
  the shell's own, so `RESERVED_ASSET_ID_NAMES` has six entries, and a name is at most 64 characters
  and a value 2,000, as AAS Part 1 has it. (#886)

- **Fifteen battery values are keyed by language, and four of them move to a new key.** Schema
  v2.12.0 now states the ten waste-battery information items and `detailedComposition` as a map
  from a language tag to the text, as `{"en-IE": "..."}`, changed in place because that version is
  not yet released. The three prose strings `usableExtinguishingAgent`,
  `expectedLifetimeReferenceTest` and `notInUseTemperatureReferenceTest`, and the list
  `usageHistory.negativeEvents`, are already released as plain text, so each stays under its key,
  marked Legacy, and its successor is a new key beside it: `extinguishingAgent`,
  `cycleLifeReferenceTest`, `notInUseTemperatureRangeTest` and
  `usageHistory.negativeEventsDescription`, the last one text for the whole history, not a list.
  Each successor carries the disclosure of its legacy key, and the last also carries its
  personal-data mark. The requirement rows move to the new keys, so a first publish refuses a
  battery that omits the three and no longer refuses one that omits the legacy strings, which stay
  readable and optional. In the typed battery the ten waste items and `detailed_composition` are
  `Option<LocalizedText>` instead of `Option<String>`, and four fields are added. A tag is a
  two-letter ISO 639-1 language and a two-letter ISO 3166-1 country, read in either case and
  written in canonical case. **Migration:** write each of the fifteen values as a language map,
  and state the three new keys before a first publish. A plain string under a changed key no
  longer reads. (#814)

- **`AasSubmodelElement` gains a variant, `MultiLanguageProperty`.** The enum is not
  `#[non_exhaustive]`, so a `match` over its variants with no wildcard arm stops compiling. The arm
  is reached as well as required: the battery projection returns one for each of
  `extinguishingAgent`, `cycleLifeReferenceTest` and `notInUseTemperatureRangeTest` that a battery
  states. Its `value` is a non-empty list of `AasLangString`, a language and a text. **Migration:**
  add an arm for `AasSubmodelElement::MultiLanguageProperty`, or a wildcard arm where the element
  is of no interest. (#814)

- **`ProductGroupAccessPolicy` gains a public field, `language_map_paths`.** It lists where the
  schema declares a language map, as the steps that lead there: `Some` for a key, `None` for a step
  into a list. A struct literal that names every field stops compiling.
  **Migration:** add `language_map_paths: Default::default()` to a policy written by hand for a
  payload with no language map. A policy built from a schema fills it. (#814)

- **The battery content table follows version 4 of the Commission's guidance, and three points move
  to the key that states their format.** *Digital Batteries Passport, data points by category*,
  version 4 (19 November 2026), gives each data point a format. Data point 41, the marking of
  Art. 13(4), is Yes/No, so its row moves from `markingInformation` to
  `separateCollectionSymbolApplied`: either answer is a statement and satisfies it, and absent
  does not. Data point 46, the detailed composition, is free text, so its rows move from
  `cathodeMaterial`, `anodeMaterial` and `electrolyteMaterial` to `detailedComposition`. Data point
  47, the part numbers and the contacts of sources for replacement spares, is one data point given
  as web link(s), so its rows move from `componentPartNumbers` and `sparePartsContacts` to
  `sparePartsDocument`, any one reference of which satisfies it. Each key that loses a row stays
  readable and becomes optional, and is never barred. A first publish therefore refuses a battery
  that omits the new three, and no longer refuses one that omits the six. Data point 25, the rated
  capacity of point 1(g), is not to be filled as a repetition of data point 11, and its row is
  dropped: it named a top-level key no schema declares, so it could never be reached, and
  `annex_xiii_requirement("ratedCapacityAh", ..)` now answers `Unknown`, not `NotApplicable`. Data
  points 5 (the manufacturer's web and email address) and 40 (the discharge C-rate) are optional
  in version 4 and have no row, as the table has no optional level. The table and its comments
  cite the version and its numbering, the applicability wording version 4 gives for data points 51
  to 71 is recorded and changes no level, and the CIRPASS-2 crosswalk follows the moved rows.
  **Migration:** state `separateCollectionSymbolApplied` (`true` or `false`), `detailedComposition`
  and `sparePartsDocument` before a first publish. The structured composition, the part numbers,
  the contacts and the marking text may still be stated. (#844)

- **`dueDiligenceUrl` is not to be filled before 18 August 2028, a year later than it was.** Data
  point 19 of version 4 of the Commission's guidance has the information of the report of Art.
  52(3) required in the passport from 18 August 2028, where version 2.0 said August 2027. The law
  has not moved: Art. 48(1), as replaced by Regulation (EU) 2025/1561, applies the due diligence
  obligations from 18 August 2027, and `DUE_DILIGENCE_REQUIRED_FROM` stays that date. Only the
  passport's content moves, to the new constant `DUE_DILIGENCE_PASSPORT_FROM`.
  `due_diligence_scope` answers `NotYetBinding` for a battery placed before it, the row of the
  table follows, and the obligation calendar's `battery.due-diligence-report` event is on 18 August
  2028, citing Art. 52(3) and the guidance. **A change of behaviour:** a battery placed on the
  market from 18 August 2027 to 17 August 2028 that states `dueDiligenceUrl` is refused at first
  publish, where it was accepted from 2027, and an operator placing a battery in that window is no
  longer asked for `dueDiligenceOperatorScope`. A battery placed from 18 August 2028 is judged as a
  battery placed from 18 August 2027 was. **Migration:** leave `dueDiligenceUrl` out of a battery
  placed before 18 August 2028. (#844)

- **A first publish holds `productGroupData` to the schema version the passport declares.**
  `Passport::transition_to` now runs `Passport::check_declared_schema` on `Draft` to
  `Published`, which validates the data strictly against the registry's schema for the
  declared `schema_version` and refuses otherwise, naming `/schemaVersion` and every failure. A
  draft is never upcast on a read, so one that declared an older version could be handed a key
  only a later version knows. The content gate reads the data by category and not by declared
  version, and a served view drops every key the declared version does not classify, so such a
  draft would have published with those keys missing from what readers receive. A declared
  version the registry has no schema for is refused, not skipped; an untyped product group is
  checked only where the registry holds a schema for it. Nothing is upgraded or rewritten, and
  a republish is not judged again. The check is not available on `wasm32`, where the registry is
  not. **Migration:** declare the schema version the data was written for before publishing a
  draft. (#835)

- **The mandatory-content gate treats text that is only whitespace as absent.**
  `Passport::check_category_content`, which a first publish runs, and the battery plugin's
  content findings read a mandatory path holding a string that trims to nothing as missing,
  for every mandatory path and not only the new ones, and say it is "absent or blank". The
  ten `wasteBatteryManagement` members of battery schema v2.12.0 carry the same rule in
  the schema, so a blank item no longer validates either. **Migration:** state the text, or
  leave the field out. (#835)

- **`BatteryData` gains eight fields, and the battery content table asks for the typed forms.**
  Battery schema v2.12.0 states five pointers to documents as typed references, the ten
  waste-battery items of Art. 74(1) points (a) to (f) of Regulation (EU) 2023/1542 one by one,
  every Art. 13(5) symbol as a list, and the detailed composition of Annex XIII point 2(a) as
  text. Each goes under a **new key**, beside the key it improves on, which keeps its type and
  stays readable as a legacy field: a passport written by this build is read by a build that
  knows only the earlier keys, and such a build refuses a known key in a new shape. The new
  keys are `euDeclarationOfConformityDocument` (public) superseding `euDeclarationOfConformity`,
  `dismantlingInformationDocument` (restricted) superseding `disassemblyInstructionsUrl`,
  `safetyMeasuresDocument` (restricted) superseding `safetyMeasures`, `testReportDocument`
  (conformity) superseding `testReportResults`, `wasteBatteryManagement` (public) superseding
  `wasteBatteryInformation`, `chemicalSymbols` (public) superseding `hazardSymbol`,
  `sparePartsDocument` (restricted) beside `componentPartNumbers` and `sparePartsContacts`, and
  `detailedComposition` (restricted) beside the structured material arrays. `safetyMeasures`
  and `testReportResults` are now superseded: they keep their type and their class and still
  read. `wasteBatteryInformation` is never read as any one of the ten items. The ten items and
  `detailedComposition` are keyed by language (see the entry on that). Each Annex XIII point is
  owed once in the content table. The table drops the rows of `euDeclarationOfConformity`, `disassemblyInstructionsUrl`,
  `wasteBatteryInformation`, `hazardSymbol`, `safetyMeasures` and `testReportResults`, and adds
  a row for `euDeclarationOfConformityDocument`, `dismantlingInformationDocument`,
  `safetyMeasuresDocument`, `testReportDocument`, each of the ten waste items (named by its
  dotted path) and `chemicalSymbols`. `sparePartsDocument` and `detailedComposition` carry the
  rows of points 2(b) and 2(a), as version 4 of the Commission's guidance gives those points as
  links and as free text (see the entry on that version). A battery draft that
  states only a superseded key is refused at first publish until it states the typed form,
  though it still reads. **Migration:** add `eu_declaration_of_conformity_document: None`,
  `dismantling_information_document: None`, `spare_parts_document: None`,
  `safety_measures_document: None`, `test_report_document: None`,
  `waste_battery_management: None`, `chemical_symbols: None` and `detailed_composition: None`
  to existing `BatteryData` struct literals. (#787, #810, #825)

- **`HarmfulEvents` gains five fields, and the stationary and light-means state of health three.**
  Battery schema v2.12.0 adds to `harmfulEvents` the hours above and below the temperature range,
  in any state and while charging, and `overchargeEvents`. The `StationaryOrLmt` set of
  `StateOfHealth` gains `remaining_capacity_ah`, `remaining_power_capability_w` and
  `self_discharge_rate_series`. A struct literal of `HarmfulEvents`, or of that set, that names
  every field no longer compiles. Every new member is optional and omitted when absent, so a
  passport written before them reads as it did, and one that carries them reads on a build that
  knows only the earlier members, which ignores a key it does not know. No existing member
  changes its type or becomes optional: `self_discharge_rate_pct_per_month` stays required in
  its set. **Migration:** end existing `HarmfulEvents` literals with `..HarmfulEvents::default()`
  and add `remaining_capacity_ah: None`, `remaining_power_capability_w: None` and
  `self_discharge_rate_series: None` to existing `StationaryOrLmt` literals. (#788, #811, #817)

- **Publishing refuses a field the guidance marks not to be filled.**
  `Passport::check_mandatory_content` and `check_category_content`, which a first publish
  runs, now refuse a battery that states a field the content table marks not applicable for its
  category and facts, with one error at the field, when the value is not `null` and not
  blank. Until now only the battery plugin warned. The fields are the deferred ones
  (`carbonFootprintDeclaration`, `carbonFootprintClass`, `co2ePerUnitKg` and the four
  `recycledContent*Pct` shares) and the one a category does
  not owe (`capacityThresholdForExhaustionPct` for LMT and industrial batteries).
  `dueDiligenceUrl` is refused only while the table says it is not to be filled for the placing
  date, and is accepted from 18 August 2028 where Art. 47 does not exempt the battery (see the
  entry on that date). A
  republish is not judged again. The plugin's warning is unchanged. **Migration:** remove those
  fields from a draft before publishing it. (#839)

- **The battery identification is any one of three fields, and `mandatory_fields` no longer lists
  `batteryModelId`.** Art. 38(6) has a battery bear a model identification with a batch or
  serial number, or a product number, or another element allowing its identification, and the
  Commission's guidance row for it reads the same. `batteryModelId`, `batteryProductNumber` and
  `batteryOtherIdentificationElement` are now alternatives, each mandatory by name in every
  category and met when any one is present and not blank, where `null` and blank text count as
  absent. `dpp_rules::batteries::passport_content::mandatory_alternatives` yields the group
  for a category, and `mandatory_fields` leaves its members out, since none is owed alone. The
  publish gate refuses a battery that states none with one error naming all three, and the battery
  plugin reports the group as one entry of its missing-content finding. A battery identified only by
  a product number or another element no longer fails first publish. **Migration:** a caller of
  `mandatory_fields` that checked the identification there also calls `mandatory_alternatives`
  and accepts a group met by any member. (#839)

- **`BatteryData` gains twelve fields.** Battery schema v2.12.0 adds
  `cycle_life_discharge_c_rate`, `battery_product_number`,
  `battery_other_identification_element`, `certified_usable_energy_kwh`,
  `power_to_energy_ratio_w_per_wh`, `initial_self_discharge_rate`, `due_diligence_assurances`,
  `carbon_footprint_declaration`, `minimal_voltage_temperature_range`,
  `nominal_voltage_temperature_range`, `maximum_voltage_temperature_range` and
  `separate_collection_symbol_applied`, each optional and omitted when absent, so a passport
  written before them reads as it did and one that carries them reads on a build that knows
  only the earlier keys. `dpp-domain` gains the types `SelfDischargeRate`,
  `CarbonFootprintDeclaration`, `CarbonFootprintByStage`, `CarbonFootprintReview` and
  `CarbonFootprintReviewType`; `due_diligence_assurances` holds a `DocumentList` (see the entry on
  document lists).
  **Migration:** add `cycle_life_discharge_c_rate: None`, `battery_product_number: None`,
  `battery_other_identification_element: None`, `certified_usable_energy_kwh: None`,
  `power_to_energy_ratio_w_per_wh: None`, `initial_self_discharge_rate: None`,
  `due_diligence_assurances: None`, `carbon_footprint_declaration: None`,
  `minimal_voltage_temperature_range: None`, `nominal_voltage_temperature_range: None`,
  `maximum_voltage_temperature_range: None` and `separate_collection_symbol_applied: None` to
  existing `BatteryData` struct literals. (#804, #817, #818, #819)

- **`ManufacturerInfo` gains `website`, `email` and `telephone`.** Art. 38(7) of Regulation (EU)
  2023/1542 has a manufacturer indicate its "postal address, indicating a single contact point,
  and, if available, web and email address", and Annex VI Part A(b) of Regulation (EU) 2026/405
  has the passport include "the name, postal and electronic address and telephone number of the
  manufacturer"; one `electronic_address` could hold none of the three separately. The fields
  are optional, serialised `website`, `email` and `telephone`, omitted when absent, and public.
  They sit beside `electronic_address`, which stays the ESPR Art. 27(6) contact channel.
  `Passport::validate` refuses a `website` that is not an absolute `http` or `https` URL, an
  `email` without exactly one `@` with text on each side, and a blank `telephone`, each at its
  own pointer. The battery projection reads `manufacturerWebsite` and `manufacturerEmail` from
  `website` and `email`, and classifies `electronic_address` as before only when neither is
  stated, so a document written before the fields existed still projects. The Commission's
  battery model has no telephone element, so the number is not projected. Each contact member
  that is absent, `manufacturerWebsite` or `manufacturerEmail`, is listed as omitted with its
  reason. The projected `mailto:` URI percent-encodes the address as RFC 6068 section 2 has it,
  so `sales#team@example.com` is `mailto:sales%23team@example.com` and not a link to `sales`;
  a value already a `mailto:` URI, in any letter case, is left as it is. The `electronic_address`
  fallback recognises `http://`, `https://` and `mailto:` in any letter case, as URI schemes are
  case-insensitive, and emits the value as stated. The `website` takes its scheme in any
  letter case, as RFC 3986 section 3.1 has an implementation accept it, because it is
  followed and never compared; identifiers keep the lower-case form. **Migration:** add
  `website: None`, `email: None` and `telephone: None` to existing `ManufacturerInfo` struct
  literals. (#824, #829)

- **`FacilitySnapshot` gains `locality` and `region`, so a place of manufacture is not a text
  convention.** Annex VI Part A point 3 of Regulation (EU) 2023/1542 requires "the place of
  manufacture (geographical location of a battery manufacturing plant)", and a facility held
  only a country and an address string. Both fields are optional, serialised `locality` and
  `region`, omitted when absent, and public. The battery projection now reads
  `manufacturingPlace` from the passport's facility when it states a country and a town or a
  region: the country as its alpha-3 form, `manufacturingCity` from `locality` and
  `manufacturingRegion` from `region`. Otherwise it reads the battery's `manufacturingPlace`
  text as before, so a document written before the fields existed still projects. The text
  field is unchanged. **Migration:** add `locality: None` and `region: None` to existing
  `FacilitySnapshot` struct literals. (#815)

- **`ManufacturerInfo` gains `identifier`, the manufacturer's own unique identifier.** It is
  an `ActorIdentifier`, the type the responsible operator uses, serialised `identifier`,
  omitted when absent, and public with the rest of the manufacturer. It carries the
  manufacturer's identifier whoever the responsible operator is: CIRPASS-2's battery shapes
  (0.4.1) require a unique manufacturer identifier. The Commission's battery model has no
  element for it, so the projection is unchanged. Its JSON-LD term is a literal, as the
  operator's and the facility's identifiers are. **Migration:** add `identifier: None` to
  existing `ManufacturerInfo` struct literals. (#816)

- **`ManufacturerInfo` gains `registered_trade_mark`.** Art. 38(7) of Regulation (EU)
  2023/1542 has a manufacturer indicate its "name, registered trade name or registered trade
  mark", and a mark is not a trade name. The field is serialised `registeredTradeMark`,
  omitted when absent, and public. The battery projection emits it as
  `manufacturerIdentification.manufacturerTrademark` and lists the element as omitted, with
  its reason, only when no mark is recorded. **Migration:** add `registered_trade_mark: None`
  to existing `ManufacturerInfo` struct literals. (#804)

- **`Passport` gains `content_specifications`, the content specifications it follows.** It is
  serialised `contentSpecifications`, omitted when empty, and public. For a battery registered
  with the EU registry the entries are the Commission's specification IRIs, one per level. The
  list is recorded and never recomputed, as `applicable_instruments` is: a later specification
  release must not rewrite what an issued passport claims to follow. The entries are
  identifiers and are never fetched. `Passport::validate` refuses an entry that is empty, is
  not an absolute `http` or `https` IRI, or repeats an earlier one, and reading refuses
  nothing, so a stored or fetched document keeps what it says. The JSON-LD term is a plain
  term: each entry is a string literal and never a node. The field is protected from
  patching. The battery projection emits the list unchanged as `contentSpecificationIds` in
  the document of every level, and leaves the element out, with its reason, when none is
  recorded. **Migration:** add `content_specifications: Vec::new()` to existing `Passport`
  struct literals. A document written before the field reads back as empty. (#786)

- **`TransferRecord` gains optional `effective_at` and `evidence_refs` fields.** The
  effective date and typed SHA-256 document references are included in both transfer
  signatures when present; when absent, the signing payload is unchanged, so pre-existing
  signatures remain verifiable. **Migration:** add `effective_at: None` and
  `evidence_refs: None` to existing `TransferRecord` struct literals. (#730)

- **`Gs1LinkType` gains `DefaultLink`.** It parses `gs1:defaultLink` and
  `https://ref.gs1.org/voc/defaultLink`, writes the canonical URI, and serializes as
  `defaultLink`. Exhaustive matches must handle the new variant. With no requested link
  type, `negotiate` now prefers an accessible default link over an earlier candidate when
  one is present. **Migration:** add a `DefaultLink` arm to exhaustive matches. (#790)

- **`RegistryValidationError::SubmissionPassportInvalid`'s field `source` is renamed `cause`.**
  A field named `source` is reserved as an error's cause under the standard error convention,
  and the message already carries the inner error. **Migration:** match on `cause`. (#830)

- **`ProductGroupPayload` gains a required method, and `Passport::validate` checks every
  actor identifier.** `actor_identifiers` names each economic operator or facility identifier
  a product group's data holds, with its JSON pointer. Each group answers in its own file, and
  only the battery's answer can be non-empty: the manufacturing plant of its carbon footprint
  declaration. The method has no default and the trait is not sealed, so an implementation
  outside this crate stops compiling. `Passport::validate` now checks the identifiers of the
  manufacturer, the responsible operator, the facility and those the method names, and refuses
  one read as `Unrecognised` or `Gs1Unverified`. A facility identifier under a scheme this
  build does not know used to pass. The default `find_by_identity` now fails with the "not
  evaluated" validation error when a draft or published passport of the identity's product
  group holds product-group data this build cannot read, where it answered `None`; records of
  other product groups are not checked. A republish from `Suspended` refuses the same unread
  data and an actor identifier that fails its check, and does not run the content requirements
  again. **Migration:** answer `actor_identifiers`, with an empty list where the act names no
  operator or facility by identifier, and replace an unrecognised or unverified identifier
  before writing. Treat a row whose `find_by_identity` lookup fails as one that cannot be
  classified, not as a new row, and do not report an unreadable record as absent in an
  override. A suspended passport that holds unread data or an unverified identifier stays
  suspended, since a published record cannot be edited: keep it suspended until a build can
  read it, or retire it and publish a corrected passport. (#840)

- **`dpp-registry` takes its routes from the Commission's published OpenAPI specification.** The
  registry and dashboard documents of 18 December 2026 replace the routes read from the
  registry's web client. `REGISTRATION_PATH` is now `SUBMISSION_PATH` (`/dpp/submission`, for
  `POST` and `PUT`), `PRODUCT_GROUPS_PATH` is `/dpp/product-groups`, and
  `TASK_RESULT_PATH_TEMPLATE` and the invented `STATUS_PATH_TEMPLATE` are removed. A task is read
  at `TASK_PATH_TEMPLATE` and `TASK_ITEMS_PATH_TEMPLATE`, and a registration's status on its
  record at `RECORD_PATH_TEMPLATE`. The endpoints' `api_version` is `2.0.0`.
  `EuRegistryEnvelope` is not the published request body. **Migration:** use the new names, and
  do not send the envelope to `SUBMISSION_PATH`. (#864)

- **`RegistryBasis` gains `Published`, and what the specification states now carries it.** That
  covers the routes, the idempotency header, the error statuses and the 409 for a reused key.
  `is_observed` answers `false` for them. **Migration:** ask `is_backed` whether a value is ours.
  (#864)

- **`RegistryErrorBody` gains `code`, `status`, `correlation_id` and `timestamp`,** the rest of the
  published error body, and `is_idempotency_key_reused` reads `code` as well as `sub_code`. A 409
  with that code means the key was reused with a different request body and nothing was created,
  not that the request had already succeeded. **Migration:** send the new body under a new key.
  (#864)

- **`RegistrySyncPort` follows a submission by its task identifier, and a reused key no longer
  reads as "already held".** The Commission's published API takes only the task identifier, so
  `SubmissionAcknowledgement::Accepted` and `SubmissionLookup::Found` carry `task_id` in place of
  `correlation_id`, on the wire `taskId`, and `check_submission` and `confirm_submission` take it.
  `SubmissionLookup::Ambiguous` lists `task_ids` in place of `candidates`.
  `SubmissionAcknowledgement::AlreadyHeld` is replaced by `KeyReused`: a 409 for the key means it
  was used with different content and nothing was created, while a repeat with the same content is
  accepted again under its first task. `TransferReport::AlreadyHeld` is removed, since closing a
  notification on that conflict records a handover the registry never took.
  `SubmissionReport::Failed` is new, for a task that failed technically and ruled on nothing, and
  `is_terminal` is `true` for it, so it no longer implies a ruling.
  `GhostRegistrySync` answers with a `GHOST-TASK-` identifier. **Migration:** pass the `taskId` of
  the 202 reply, and submit the same request again when an answer was lost. Look an earlier
  submission up on `KeyReused` before submitting under a new key, answer a transfer's conflict
  with `Refused`, answer a repeated notification with where the first one stands now, and submit a
  `Failed` passport again under a new `request_id`. An answer stored by an earlier version that
  holds a correlation identifier or says "already held" does not deserialise, because a
  correlation identifier is not a task identifier. (#869)

- **A passport this build could not read in full can still be read, and no longer saved.** An
  older build ignored the keys a newer one had written, and saving the passport dropped them with
  no error, after a rollback or during a rolling upgrade. `Passport::from_stored` now compares the
  document with what it would write back and records the difference in the new field
  `Passport::left_out`: a key at any depth, and a value read as `Other` because this build does not
  know it, such as a new life-cycle stage of a carbon footprint. `Passport::transition_to` refuses to publish such a
  passport, and the default `PassportRepository::patch_fields` refuses to change it, with the new
  `DppError::LeftOut`, which names the keys and values as JSON pointers: the first 100, or fewer once
  they hold 64 KiB of text. Suspending or retiring it stays possible. The field is not serialised,
  and a newer document read in full can be saved.
  **Migration:** add `left_out: Default::default()` to `Passport` struct literals, and call
  `Passport::check_nothing_left_out` wherever a store or a back-up provider writes a whole
  passport. A build without this check must not write to a store that a newer one has used. (#863, #977)

- **A plugin says itself whose it is.** `PluginIdentity` gains `license`, `author` and `homepage`,
  and `DppProductGroupPlugin` no longer fills them in. Until now every plugin, a third party's
  too, was described as written by Odal Node, under Apache-2.0, with this repository as its
  homepage. A host reads them from `PluginDescriptor`, where `author` is a `String` and no longer an
  `Option` (see the entry on the descriptor). **Migration:** state the
  three in `plugin_identity`, for example as `env!("CARGO_PKG_LICENSE")`, `env!("CARGO_PKG_AUTHORS")`
  and `Some(env!("CARGO_PKG_HOMEPAGE"))`, which read them from the plugin's `Cargo.toml`. (#875)

- **A plugin's `Validator` tells a value of the wrong type from a missing one.** Every check reports
  `type` for a value that is there and is not what it asks for, and `missing` only for one that is
  absent or `null`. Ten checks reported `missing` for both, `optional_positive_int` reported
  `invalid_type`, and three optional number checks `out_of_range`. A negative whole number, where one
  of at least 1 is asked for, is `out_of_range`. **Migration:** match on `type` where a code is
  read. (#875)

- **`PluginResult::metrics` is a `BTreeMap`.** A result now lists its metrics in the same order every
  time, and a compiled plugin no longer asks its host for random numbers, which it did only to seed
  the `HashMap`. **Migration:** replace the type where the field is built by hand. (#875)

- **A product group plugin is a WebAssembly component, and it may ask its host for nothing.** The
  contract is version 2.0. It is a typed interface, `odal:plugin/product-group`, in the interface
  file `wit/plugin.wit` of `dpp-plugin-traits` (also the constant `WIT`), and it replaces the seven
  exported functions that passed JSON through shared memory. Product data is still JSON text,
  everything else is typed. A plugin imports nothing, so it can reach neither files, network,
  clock nor random numbers. A plugin compiles for `wasm32-unknown-unknown` with the linker
  `wasm-component-ld`, which comes with Rust, and no longer for `wasm32-wasip1`. A plugin compiled
  before this does not load. **Migration for a plugin:** set that linker in `.cargo/config.toml`,
  add the parameter `context: &PluginContext` to `validate_input` and `calculate_metrics`, and
  compile again. **Migration for a host:** generate bindings from the
  interface file, and grant the component nothing. (#876)

- **A host learns which contract a plugin was built for before the plugin runs.** The version is part
  of the name a component exports, and `check_contract` reads it from the names alone. It refuses a
  plugin that imports anything, one without the contract, one for another version, one whose version
  cannot be read and one that exports the contract twice in the host's major version, each with its
  own `PluginRefusal`. Until now a plugin was asked by running
  it, and one that described itself in terms this build does not know gave an answer that could not
  be read. `check_compatibility`, `CompatibilityStatus`, `AbiVersion`, `ABI_VERSION_MAJOR`
  and `ABI_VERSION_MINOR` are removed, and `ContractVersion::CURRENT` is the version of this build.
  **Migration:** call `check_contract` with the component's import and export names, then
  `PluginDescriptor::check_product_group` and `check_schema_version`. (#876)

- **What a plugin says about itself is one `PluginDescriptor`.** It replaces `PluginMeta` and
  `PluginCapabilities`, and `DppProductGroupPlugin::descriptor` replaces `meta` and `capabilities`.
  The capability list, the minimum host version and the plugin's own fuel and memory limits are
  gone: every plugin here declared the same three capabilities and no limits, and limits are the
  host's to set. `AbiResult` and
  the `PluginError` variants `UnsupportedProductGroup` and `CapabilityNotAvailable` are removed, and
  the contract types are no longer read or written as JSON. `PluginCapability` is removed, and so are
  the functions of `dpp-plugin-sdk` that carried JSON over shared memory: `abi::host_alloc`,
  `host_dealloc`, `read_input` and `write_output`, and `validate_bytes`, `describe_bytes`,
  `metadata_bytes`, `calculate_metrics_bytes` and `generate_passport_bytes` with their `run_`
  counterparts. `export_plugin!` replaces them all. (#876)

- **A plugin refuses data in a schema version it does not declare.** A plugin built with
  `dpp-plugin-sdk` answers `PluginError::UnsupportedSchemaVersion` when the context names a version
  outside its range, also when the host did not check. (#876)

- **`PluginHost::compute` takes the date whose law governs the product.** `ComplianceRegistry::compute`
  has always been given it, and a registry that hands the work to a plugin had no way to pass it on.
  **Migration:** pass `law_in_force_on` through, and hand it to the plugin as
  `PluginContext::law_in_force_on`. Pass `None` when no date is known, and never today's date. (#878)

- **Data that a plugin's `validate_input` refuses is never assessed.** The contract says so, and the
  SDK left it to each plugin to call `validate_input` first. The SDK now calls it before
  `calculate_metrics`. **Migration:** none, and a plugin may drop its own call. (#880)

- **A metric that is not a finite number fails the assessment.** `PluginResult::with_metric` and
  `maybe_metric` dropped such a value without a word, so a calculation that had gone wrong looked like
  a metric that does not apply. The value is now kept, and the SDK refuses the result and names the
  metric. **Migration:** leave out a metric that has no value, as `maybe_metric` does for `None`.
  (#880)

- **A plugin no longer returns the product data to store.** `generate_passport` is gone from the
  contract and from `DppProductGroupPlugin`. Every plugin here returned the data it was given, and it
  let a plugin change what an operator had declared before that was signed. A plugin assesses product
  data and leaves it as it is. **Migration:** delete the method, and store the data the operator
  declared. (#881)

- **A plugin says that a product breaks the law only where a law says so.** Five plugins gave a
  verdict that no act supports, and each now answers `NotAssessed` and passes the figures on.
  Electronics called energy classes E to G and a repairability score below 4 non-compliant, and
  Regulations (EU) 2023/1669 and 2023/1670 set no lowest class and no lowest score. Steel and
  aluminium did so for a carbon intensity above a typical value, and called one below it compliant;
  that value is gone from what they report.
  Textile called fibres that add up to 100 % compliant. Detergent called a surfactant that is not
  biodegradable non-compliant, where Regulation (EU) 2026/405 applies from 23 September 2029 and
  Art. 4(2) exempts some: it is now a warning that names the surfactant. **Migration:** a host that
  stopped a publication on one of these no longer does. (#883)

- **The toy and battery plugins judge a product by the law of the day it was placed on the market.**
  A toy without the CE marking is non-compliant when it was placed from 1 August 2030, when
  Regulation (EU) 2025/2509 starts to apply, and gets a warning before that or without a date. A
  battery with a recycled share below a minimum of Art. 8 of Regulation (EU) 2023/1542 that binds it
  is now non-compliant, where the plugin said "binding for this battery" in a warning. A minimum that
  does not bind it stays a warning, and so does one that may not: for a chemistry the check does not
  know by name, and for an industrial battery, since Art. 8 leaves out those with exclusively external
  storage and the data does not say which they are. `known_chemistry_metals` tells the chemistries
  apart. (#883)

- **A status and its violations have to agree.** A result is `NonCompliant` when a violation is named,
  and only then. The SDK refuses any other, and `PluginResult::status_matches_violations` lets a host
  do the same. Until now a verdict came without a word on what was broken, from all six plugins that gave
  one. **Migration:** name each breach with `with_violation`. (#883)

- **`Validator::threshold_status` is removed.** It turned a number and a limit into a verdict, and no
  law sets the limits it was called with. **Migration:** compare the number, and name the law in a
  violation. (#883)

- **The textile plugin refuses a fibre composition that cannot be true.** Shares that do not add up to
  about 100 %, a share outside 0 to 100 and an entry without a share are validation errors, by
  the rule of `validate_fibre_composition`. They came back as a non-compliant product. (#883)

- **An electric-vehicle and a light-transport battery owe each measured figure, and not only the
  block they stand in.** Data points 51 to 56, 59 and 60 of the Commission's guidance are eight
  mandatory figures of Annex XIII point 4(a), and the content table had one row for all of
  `dynamicPerformance`. A block with one figure, or an empty one, passed a first publish. Each figure
  has its own row now, and `annex_xiii_requirement("dynamicPerformance", ..)` answers `Unknown`.
  Round trip efficiency and its fade stay conditional, and so does every figure of an industrial
  battery. **Migration:** state `ratedCapacityAh`, `capacityFadePct`, `powerW`, `powerFadePct`,
  `internalResistanceMohm`, `internalResistanceIncreasePct`, `expectedLifetimeCycles` and
  `expectedLifetimeYears` before a first publish. (#884)

### Added

- **A signature under a `did:webvh` can be checked.** The DID is a web address with a code, and its file
  is a signed history of the keys, so it outlives a new key, a move to another address, and the address
  itself. `dpp_vc::DidWebvhHistory::read` checks a whole history, fetched or copied, and
  `resolve_verification_key` finds the key a token names in it, also for a token signed before a move.
  `did_webvh_log_url` gives the URL. No I/O. A history that uses witnesses is refused.
  A copy can be old: the answer is as of its last entry. (#906)

- **A `did:webvh` can be started, changed and ended.** `dpp_vc::DidWebvhLog` writes the history that
  `DidWebvhHistory` reads: `start`, `update_keys` after a rotation or a revocation, `move_to` another address,
  and `finish`, after which nobody can change it and every passport signed by a key it still lists stays
  valid. A key it lists stays listed until the key backend has it revoked, or `withdraw` names it, so a
  maker whose computer broke loses no passport. Only a log written here can be changed. Each change is signed by a key the one before announced,
  and the end by the key of the change before it. No key can be a change key and a
  passport key, so a thief on the machine that signs cannot take over the DID. Two keys can be announced,
  and either is enough. No I/O: storing and publishing are the caller's. `DidWebvhHistory::is_finished`
  tells a verifier that a copy has not been cut off. (#908)

- **A `did:key` can be made and read.** `dpp_vc::did_key_for` writes a public key as a DID, and
  `did_key_document` gives the DID document it stands for, for all four key algorithms. It needs no
  website, and says nothing about who holds the key. (#906)

- **A key written as a Multikey is read.** `PublicKey::from_multikey` and `multikey`, for Ed25519, P-256,
  P-384 and P-521, and `resolve_verification_key` takes a method's `publicKeyMultibase`. Until now a
  document that wrote its keys that way, as many tools do, gave no key at all. (#906)

- **The keys to publish are read at one moment.** `KeyBackend::public_keys` gives the current key and the
  archived ones together. It is a provided method, so a backend of your own needs no change: it asks again
  when a rotation came in between. `PublicKeyInfo` can be compared, cloned
  and printed. (#908)

- **`just demo` shows one passport of every product group going the whole way**: assessed by its
  compiled plugin, refused without its identifier, labelled, published, shown to two audiences, signed
  and exported. It ends in an error at the first step that does not hold, and CI runs it.
  `just demo battery` does it for one group. (#902)

- **A key store file of a later format is refused, with an error of its own.** `KeyStore::open` and
  `open_and_migrate` opened one, dropped what they did not know at the next save, or called it tampered
  with. They now return the new `KeyStoreTooNew`, which names both formats, and leave the file as it is.
  No release has written such a file yet: this is for a host that will go back to this one. (#902)

- **`Validator::refuse` records a failure of a plugin's own beside the others**, so that one answer
  names them all, as the interface promises. The detergent and textile plugins gave two answers. (#887)

- **`AasSubmodelElement::id_short` and `LegalEntityIdentifier::scheme`** read what every variant has.
  (#886)

- **The draft of a year's unsold-goods disclosure has a JSON form.** `Aggregation`, `ExcludedRecord`,
  `DeliveryComparison`, `FigureComparison` and `DisclosedTotals` are written and read as camelCase
  JSON. `FigureComparison` also writes `difference`, `share` and `isWithinTolerance`, and works them
  out again when it is read. `LineDescriptions` is a map keyed by a list, which JSON does not have, so
  it is sent as a list of `LineDescription`, held to the new `line-descriptions` schema v1.0.0:
  `line_descriptions` reads one and `line_description_list` writes it. Reading puts the categories in
  the order a line is filed under, and refuses two entries for the same categories, an entry with none,
  and a malformed category, each of which would otherwise have been ignored. (#791)

- **`dpp-registry` reads the published task replies.** `AcceptedOperation` is the 202 reply to
  a submission and carries the task identifier. `RegistryTask` is a task as listed or in
  detail, with `TaskOutcome`, `SubmissionTaskData` and `ProcessingInfo`; `RegistryTaskItem` is
  the evidence for one item, with `ItemOutcome` and `SubmissionItemData`; `Page` is one page of
  either list. `RegistryTask::succeeded` answers from the business result, which a `COMPLETED`
  status alone does not give, and is `None` where the reply carries none or where the two
  contradict each other. (#867)

- **`dpp-registry` builds the published submission request.** `SubmissionRequest` is the body
  that registers passports and that corrects registered ones, with `SubmissionItem`,
  `ProductSubGroup` and `SubmissionOperation`, which names the method and the task it opens.
  `SubmissionRequest::from_submission` builds it from a `RegistrationSubmission` and the
  caller's sub-group. The published body has no field for the facility and operator
  identifiers, the commodity code or the back-up data, so those are not sent. (#866)

- **`dpp-registry` names the registration record routes, the registration identifier and the task
  types.** `UniqueRegistrationIdentifier` checks the published shape, `TaskType` includes the
  correction task, and `CORRELATION_ID_HEADER`, `MAX_IDEMPOTENCY_KEY_CHARS` and
  `MAX_CORRELATION_ID_CHARS` give the header and its limits. (#864)

- **`LocalizedText`, a text keyed by language.** It holds at least one entry, refuses a blank
  text, canonicalises each tag, refuses two tags that differ only in case, and serialises as
  `{"en-IE": "..."}` in the order of the tags. `dpp_rules::common::language` carries the check it
  uses, `canonical_language_tag` and `language_code_valid`, against 183 assigned ISO 639-1
  language codes and the assigned ISO 3166-1 country codes, in a `no_std` module with no
  dependency. (#814)

- **A language map is one value to the audience filter and to the SD-JWT VC issuer.** Both stop at
  a position the schema marks `x-multilingual`, so the class of its field covers the text whole, in
  every language it is stated in. Its keys are languages and are never matched as field names, where
  `se-AL` would answer to a rule for `seal`. `ProductGroupAccessPolicy::is_language_map` is the test
  both make: the position is compared as the schema writes it, lists included, so a mark on the items
  of a list does not cover an object at the same key, and the value holds language tags and texts and
  nothing else. Any other value there is walked member by member as before, and so is a map
  in which a rule of the policy names one of the languages. `ProductGroupAccessPolicy::from_schema`
  refuses a schema whose mark it cannot apply: one that is not `true`, that sits on a field with
  members or above another class, that holds only in a branch of `if`, `anyOf` or `oneOf`, or that
  covers the whole payload. A mark under `additionalProperties`, or under a keyword the policy does
  not read, such as `patternProperties`, refuses nothing and gives no position: the values there are
  walked member by member.
  `dpp_domain::localized_text::marks_language_map` reads the mark, for this and for the JSON-LD
  context. (#814)

- **`DocumentReference` carries an optional `language`.** It takes the same tag, reads it in either
  case, writes it in canonical case, and refuses a tag that is not one through
  `DocumentReference::with_language`. A reference without one reads and writes as before. (#814)

- **The battery's language-keyed text reaches the three projections.** A schema property marked
  `x-multilingual` is a JSON-LD `@container: @language` term, and the context generator fails the
  build on a position that is a language map in one schema version and a plain value in another.
  The AAS projection states three of them as a `MultiLanguageProperty`: `extinguishingAgent`,
  `cycleLifeReferenceTest` and `notInUseTemperatureRangeTest`. The other twelve, the ten waste
  items, `detailedComposition` and `usageHistory.negativeEventsDescription`, are not projected to
  the AAS, as their plain-text forms were not. `multi_language_property` refuses a text longer
  than the 1023 characters an AAS language string holds with the new
  `AasError::LanguageTextTooLong`, and never cuts it to fit. That refuses the whole export of the
  passport, the shell and every submodel, and falls back to no plain string. A passport is
  published without an AAS being built, and `LocalizedText` has no length limit, so a text no AAS
  can carry is found when an export is asked for. **Integrations that need the AAS** build it
  before they publish, and answer the refusal by correcting the text in a new revision, never by
  rewriting the signed record. The registry projection emits all fifteen as the Commission's
  language map, and `relatedResource.language` from a document's language. A battery that holds
  only a legacy plain string still omits that element, with a reason saying the text has no
  language. (#814)

- **`DocumentReference` implements `Hash`.** It already compared by every member, and the hash
  agrees with that comparison. A due diligence assurance list is now checked for a repeated
  reference in one pass instead of by comparing every pair. (#839)

- **`dpp-domain` gains `DocumentReference`, a typed pointer to a document that any product group
  can use.** It holds a `url`, a `mediaType` and an optional `title`, serialised under those
  names. Its optional `integrity` and `language` have entries of their own. The `url` is a locator and is checked with
  `check_web_locator`: an absolute `http` or `https` URL with a host, in printable ASCII, the
  scheme in any letter case. The media type is stored as the operator declares it, and is never
  fetched and never guessed from the extension of the link. A blank title is refused. The checks
  run on construction and on reading, so a stored reference that could not have been built cannot
  be read, and a member this build does not know is ignored, so a reference a later build writes
  still reads. Battery uses it first. (#810)

- **`dpp-rules` gains `check_media_type` and `is_media_type`.** In `dpp_rules::common::media_type`,
  they check a bare `type/subtype` of RFC 6838 section 4.2 restricted names, up to 127
  characters each, and refuse parameters. They check syntax only: that a type is registered is
  IANA's to say. (#810)

- **`DocumentReference` gains an optional `integrity`, and `dpp-rules` gains `check_integrity` and
  `is_integrity`.** Version 4 of the Commission's guidance (19 November 2026) has the documents of
  data points 43 and 47 to 50 linked "and corresponding integrities". `integrity` is the digest the
  document at the link is expected to have, in the W3C Subresource Integrity syntax
  `<algorithm>-<base64 digest>`: `sha256`, `sha384` or `sha512` in lower case, a hyphen, and the
  standard padded base64 of a digest of exactly that algorithm's length (44 characters ending in
  one `=`, 64 and none, 88 ending in `==`). It is **one** hash: a list of hashes, an option, the
  URL-safe alphabet and surrounding whitespace are refused, where Subresource Integrity itself
  would allow them. The algorithm travels in the value, so a move to a stronger one needs no new
  member. The value is stored as declared and never computed or checked against the document, and
  nothing in the workspace hashes anything for it. `check_integrity` in
  `dpp_rules::common::integrity` checks the syntax, `no_std` and without a dependency, and
  `DocumentReference::new`, which now takes the value as a fourth argument, and reading both run
  it, so a stored reference that could not have been built cannot be read. Battery schema v2.12.0
  declares `integrity` in every place a reference sits, labelled as the reference is, and a
  schema test holds the pattern and the type to the same answer. The Commission's semantic model
  has no element for an integrity value, so the projection writes nothing for it, and a test pins
  that. The JSON-LD context gets its term from the schema, under `dpp:`. (#844)

- **`dismantlingInformationDocument`, `sparePartsDocument`, `safetyMeasuresDocument` and
  `testReportDocument` hold a list of references, and `dpp-domain` gains `DocumentList` and
  `DocumentListError`.** Version 4 of the Commission's guidance (19 November 2026) has the
  documents of its data points 47 to 50 linked as "web link(s) to the document(s)", so each of the
  four is `Option<DocumentList>` in `BatteryData` and an array in battery schema v2.12.0: never
  empty (`minItems`), and no reference twice (`uniqueItems`). The type refuses the same lists on
  construction and on read, and a test holds the schema and the type to one answer on empty
  lists, repeats, references that differ in one member, and the single object of the earlier
  shape. The four keys were added in this release, so nothing released changes shape. A reference
  that differs from another in its media type, title or integrity is another reference.
  `euDeclarationOfConformityDocument` stays one reference, as data point 43 links one document.
  The AAS battery submodel projects the dismantling information as one reference element for each
  document, in a collection of the key's name. The Commission projection's element holds one
  resource, so it emits the reference of a list of one, and leaves the element out, with its
  reason, for a list of several: it neither chooses one nor drops the others silently.
  `due_diligence_assurances` holds the same list, one reference to each assurance. **Migration:**
  wrap a reference in `DocumentList::new(vec![..])`, and a stored value in an array. (#844)

- **Battery schema v2.12.0 adds typed document references, the ten waste-battery items, the list of
  chemical symbols and the detailed composition.** The keys, and why each sits beside
  an earlier key and not in its place, are under Breaking. Every new property carries
  `x-disclosure`, the schema and the type are checked against each other by the schema
  parity tests, and a pass-through lens reads a v2.11.0 document forward. The schema and the
  types refuse the same values: a link with no host (including one emptied by user information
  or a port), a blank title, a media type that is not a bare `type/subtype`, and a repeated
  symbol. `chemicalSymbols` is a `ChemicalSymbols`, which refuses a repeat on construction and
  on read, and the draft-07 suite file for `uniqueItems` is vendored beside the others. The AAS battery
  submodel projects `chemicalSymbols` and `dismantlingInformationDocument`, as it projects the
  two they supersede. The JSON-LD context takes a term for each new key from the schema. (#787, #810, #825)

  The same schema also records more of one battery's use, every member optional, none derived
  from another, and each labelled `individual` as the member it stands beside is.
  `usageHistory` gains `chargingCycles` and `dischargingCycles` beside `chargeDischargeCycles`,
  which is now documented as the count of full cycles, and `temperatureHistogram` and
  `stateOfChargeHistogram` beside the dated readings, which stay. A histogram is stored as its
  recorder made it: a range unit, a value unit and at least one bin of a lower bound, an upper
  bound and a value that is not negative. The key fixes the quantity, so it fixes the range
  unit: the bounds of `temperatureHistogram` are in `celsius` and those of
  `stateOfChargeHistogram` in `percent`, and each is refused in the other's unit by the schema
  and by the types `TemperatureHistogram` and `StateOfChargeHistogram`, on construction and on
  read. `rangeUnit` stays in the document, which keeps it self-describing. The schema and the
  types refuse the same documents, and neither compares one bound with another, because the
  schema language cannot. `harmfulEvents` gains the time above and below the temperature range, while charging
  or not, beside the two totals, which are not read as the sum of their halves, and
  `overchargeEvents`. A count is a `u32` in the type, so the schema states the same maximum. It now does so for
  the five counts that were already there, `chargeDischargeCycles`, `deepDischargeEvents`,
  `commercialWarrantyPeriodMonths`, `expectedLifetimeCycles` and
  `dynamicPerformance.expectedLifetimeCycles`, which refuses only values the type already could
  not read.

  The state of health of a stationary or light-means battery gains `remainingCapacityAh` and
  `remainingPowerCapabilityW`, the values as measured, beside the two percentages, which stay,
  and `selfDischargeRateSeries`, the dated rates, each with the unit it was measured in (percent
  per month or per year), beside `selfDischargeRatePctPerMonth`, which stays the current rate and
  stays required. `dynamicPerformance` gains `remainingUsableEnergyKwh`, in the block of the other
  measured figures, because the electric-vehicle set of the state of health holds the state of
  certified energy and nothing else. The values are stored and never derived: a percentage
  times a rated figure would hold only if both were measured under the same conditions, and
  nothing in a passport shows that. The self-discharge series is read as recorded, in the order
  it was written. Each of these is voluntary beside the member that carries the point, or has
  no existing member to carry it, and no requirement row is added. The AAS battery submodel
  projects `remainingUsableEnergyKwh` with the other measured figures, the state of health, and the
  harmful events as part of the expected lifetime. The use history is not projected.
  (#788, #804, #811, #817)

  The same schema also adds model-level values, every one optional and none derived.
  `cycleLifeDischargeCRate` is the discharge C-rate of the cycle-life test, public, beside
  `cycleLifeTestCRate`, which is documented as the charge C-rate and keeps its requirement row.
  `batteryProductNumber` and `batteryOtherIdentificationElement`, public, are the two elements
  Art. 38(6) of Regulation (EU) 2023/1542 allows in place of a model identification with a
  batch or serial number; the registered trade mark of Art. 38(7) is already
  `ManufacturerInfo::registered_trade_mark`. `certifiedUsableEnergyKwh` sits beside the other
  model-level energy values, and `powerToEnergyRatioWPerWh` is the ratio of Annex IV Part B
  point 2 as declared, in watts per watt-hour, both public. `initialSelfDischargeRate` is a
  rate with the unit it is stated in, percent per month or per year, labelled `restricted`
  because the list it comes from shows it to persons with a legitimate interest and to
  authorities and not to the public. `dueDiligenceAssurances` is a list of
  `DocumentReference`, one per third-party assurance of a recognised due diligence scheme,
  public, never empty and never repeating, in the schema and in the type. A figure is
  refused when negative by the schema, and read by the type as the number it is; a text is
  refused when blank by the schema, and every unit is fixed by its key except the rate's,
  which states its own. The identification elements are the exception: each has a Mandatory
  row, as one of the alternatives that any one of the group satisfies. None of the other new
  keys has a requirement row: the Commission's guidance lists none of these points.
  The AAS battery submodel projects the figures and the identification elements as it
  projects their neighbours, and the initial self-discharge rate as a collection of its figure
  and its unit, and leaves the list of assurances out with the other document-shaped items. (#804, #817)

  It also adds `carbonFootprintDeclaration`, the carbon footprint declaration of Art. 7 of
  Regulation (EU) 2023/1542 (Annex XIII point 1(c)), as one public object whose members are all
  optional and none derived. It holds the footprint in kg CO2e per kWh of the total energy
  provided over the expected service life (Art. 7(1)(d)); the footprint per life cycle stage
  (Art. 7(1)(e)) as an object with one member for each of the four stages of Annex II point 4,
  so that a stage cannot be stated twice; the number of the EU declaration of conformity
  (Art. 7(1)(f)); the public version of the supporting study as a `DocumentReference`
  (Art. 7(1)(g)); the review of the study, its kind from the closed list of six of the ILCD data
  format, its day, its verifier and its report; the background database; and the performance
  class of Art. 7(2) with the ruleset that produced it. Art. 7 has the declaration, and the
  class, per battery model per manufacturing plant, so the object names the plant by the
  `ActorIdentifier` a `facility` carries, held by value and never compared with the passport's
  own facility. `carbonFootprintClass` and its ruleset keys stay readable as the legacy form of
  the class, and `co2ePerUnitKg` and the envelope's `co2ePerUnit` are untouched. The content
  table gains one row, `carbonFootprintDeclaration`, not applicable in all three categories,
  as the Commission's guidance has the declaration not filled or displayed as of February 2027
  until an implementing act sets its format: the battery plugin reports a passport that states
  it, and the publish gate refuses it (see the entry on barred fields below). The schema and the types accept and refuse the same declarations, except
  where the schema is the strict side (a negative figure, a blank text, a key the type does not
  know) and for a GLN with a wrong check digit, which a schema cannot compute and only the type
  refuses. (#818)

  The same schema states what the projection used to infer. `minimalVoltageTemperatureRange`,
  `nominalVoltageTemperatureRange` and `maximumVoltageTemperatureRange` give each voltage the
  range it is stated at, beside `voltageTemperatureRange`, which stays the one range the three
  share, and `separateCollectionSymbolApplied` states that the symbol of Art. 13(4) is
  applied. Both are public and optional, and neither is derived: a voltage with no range of its
  own is not given the shared one in the data, and the statement is never read from
  `markingInformation`. The statement carries the row of the marking point, as version 4 of the
  Commission's guidance gives it as Yes/No (see the entry on that version). The AAS battery submodel projects the three ranges as it projects the
  shared one. (#819)

- **The battery projection emits the typed resources and every chemical symbol.** `project_battery`
  now emits the EU declaration of conformity, the dismantling information, the spare part
  replacement details, the safety measures and the compliance test report results as the model's
  related resource, with its `contentType` from the stored media type, its `url` and its
  `resourceTitle` from the title. A passport that states only the superseded bare reference
  leaves the element out, with the reason, and no content type is invented. `chemicalSymbol`
  lists every symbol of `chemicalSymbols` and falls back to `hazardSymbol`. The ten waste items
  and the detailed composition are emitted as the model's language maps (see the entry on the
  battery's language-keyed text). (#787, #810, #825)

  It also emits what the individual-battery tier now stores. `selfDischargingRateSet` is the
  dated series: `selfDischargingRate` holds each rate in time order, in `percent` and per year,
  and `recordedTime` is the time of the newest rate. A rate stored per month is multiplied by
  twelve, a conversion `percent_per_year` names and states where the value is emitted, as
  `ohms_from_milliohms` does for a resistance. A series in which any rate is not a finite
  number once converted is not stated at all, because leaving one rate out would leave a hole
  in the evolution; the set is listed as omitted, with that reason. `remainingCapacity` and `remainingPowerCapability` are emitted only from the
  values stored in ampere-hours and watts, and never computed from a percentage; where only the
  percentages are stored the elements are listed as omitted, with that reason.
  `numberOfChargingCycles` and `numberOfDischargingCycles` are each stored count as the model's
  one-element array, and the full cycle count is neither split nor taken for either. The
  temperature histogram becomes the `environmentalConditionHistogramSet`, with the temperature
  as the characteristic it observes, and the state-of-charge histogram the model's
  `stateOfChargeHistogram`, each with its units as the model's measurement-unit concepts. The
  dated readings are never turned into histograms. The LMT battery's `res3` document is now
  valid and conformant under the Commission's schemas and shapes, and the two gaps the oracle
  tracked for it are closed. (#788, #804, #811)

  It also emits the model-level values, and states what it used to infer.
  `cycleLifeDischargeCRate` is the stored discharge C-rate, in the unit of the charge rate.
  `batteryIdentification` gains `productNumber` and `otherIdentificationElement`, each of which
  identifies the battery on its own, as the model allows. Each voltage is stated at its own
  temperature range where core holds one, and at the range the three share otherwise. The
  projection has no channel that says which of the two it took, so the choice is made in one
  place, where the range is chosen, and a test pins it. A range that is stated and cannot be
  stated, because a bound is not a finite number, leaves its voltage out and is not replaced by
  the shared one. `separateCollectionSymbol` is read from `separateCollectionSymbolApplied`
  and is no longer inferred from the text of `markingInformation`: stated as applied it is
  `true`, and not stated, or stated as not applied, it is left out, with a reason for each.
  The Commission's model names no carbon footprint element, so a stored declaration, class or
  figure is neither emitted nor listed as omitted. All 12 projected
  documents are valid under the Commission's schemas and conform to its shapes, and every one of
  them judges the passport node. (#804, #818, #819)

- **`dpp-rules` gains a check for a URL that is followed, beside the one for an identifier.**
  `dpp_rules::common::identifier` gains `check_web_locator` and `is_absolute_web_locator`.
  They take the `http` or `https` scheme in any letter case, as RFC 3986 section 3.1 has an
  implementation accept it, and apply every other rule of `check_web_url` unchanged, naming the
  same character in a rejection. `check_web_url` and `is_absolute_web_url` are unchanged: an
  identifier is compared as a string, so it keeps the canonical lower-case scheme.
  `ManufacturerInfo::website` is checked with the new function. (#829)

- **The GS1 check digit has one implementation, in `dpp-rules`.**
  `dpp_rules::common::identifier` gains `gs1_check_digit`, `check_gs1_key` and
  `Gs1KeyRejection`. `dpp-domain`'s `Gtin` and `Gln` and the plugin SDK's `require_gtin`
  and `require_product_identifier` all call it; the SDK carried its own copy of the
  arithmetic, which agreed with the domain's with nothing to keep it so, and that copy is
  gone. The SDK's field codes and messages are unchanged. `dpp_domain::gs1_check_digit`
  keeps its path as a re-export. `check_gs1_key` takes any key length and refuses a length
  of zero as a format error. (#746)

- **`dpp-vocab` records the Commission's DPP registry semantic artifacts.** The new
  record `ec-registry-semantic-artifacts` is the model the EU registry checks a passport
  against: core and batteries 1.0.0, read from the Commission's own ZIP and its *Semantic
  Data Guide*, both pinned by SHA-256. It is `tracked` and a `conformance-bridge`. It is
  what a battery passport is to be judged by, not a vocabulary this crate speaks, so every
  IRI under `https://repository.product-passport.ec.europa.eu/` is refused, now with that
  record named as the reason, where before the verdict was `Unknown`. (#796)

- **A product group's Rust type and its current schema are checked against each other.**
  The `schema_parity` tests build one fully populated sample per typed product group,
  serialise it, and compare its keys with the schema's properties, recursively and in both
  directions. A key the type emits that the schema does not declare fails, as does a
  property the schema declares that the type does not emit. Before, a sample checked only
  the fields it happened to set, so a property the type lacked passed every test. No new
  dependency. (#502)

- **`dpp-registry` projects a battery passport into the Commission's battery model.**
  `project_battery` reads a battery passport and returns one JSON document for each access
  level (`pub`, `res1`, `res2`, `res3`) of the battery's subgroup (`evb`, `ind` or `lmt`),
  as the Commission's battery model names them. The projection is read-only, and the
  passport is not changed. Every element the model names is either emitted or listed with
  the reason it is not, so a value the passport does not hold is never filled in. The
  granularity is the level the act fixes for batteries, item level under Art. 77 of
  Regulation (EU) 2023/1542, and a passport that states another level is refused. Portable
  and starting-lighting-ignition batteries have no subgroup and are refused, as is a
  chemistry, country or critical raw material that has no concept in the Commission's code
  lists. Text keyed by language and typed resources are emitted where the passport holds
  them in that form, and a text it states only as plain text is left out. A figure that is not a finite number and a cycle lifetime of
  zero, which the model cannot hold, are listed as omitted, and so is each member of the
  manufacturer and battery identification that the passport leaves out. (#803)

- **A plugin is told what its host knows about a product.** `PluginContext` holds the date whose law
  governs the product, and the schema version of the data. It comes beside the data, so the data
  itself stays what a passport holds. (#876)

- **`Validator::optional_object_range` checks a number inside an object**, such as `overall` in
  `repairabilityScore`. (#883)

### Changed

- **`dpp-registry`'s error types derive `thiserror::Error`.** `RegistryValidationError`,
  `EuRegistryError` and `ProjectionError` no longer implement `Display` and `Error` by hand,
  as the other library crates already do. Every message and every variant is unchanged apart
  from the rename listed under Breaking, and none of the three exposes a cause. `dpp-registry`
  now depends on `thiserror` directly. (#830)

- **A served view no longer reads the schema again.** `ProductGroupAccessPolicy::for_schema_version` read
  the policy out of the schema on every call, and every view of a passport calls it. For a battery that is
  a schema of 114 KB: the public view of a small battery passport took 4.0 ms and takes 0.06 ms. A
  policy is now kept once it has been read. What a view shows is unchanged. (#919)

### Fixed

- **The furniture lens from v1.1.0 to v1.2.0 is not marked `lossy` any more.** It refuses a mattress and passes
  every other record through whole, so nothing is lost. (#995)

- **The audience filter is not held up by one long name.** A document of 64 KB with a name made of dashes kept
  `filter_by_audience` busy for minutes in a test build, because every rule skipped the dashes again for every
  field below. They are skipped once now. A long name above many hidden fields also made `redacted_fields`
  far larger than the document. That list holds at most 1 MiB of text now, and what is withheld does not
  depend on it. (#976)

- **A passport's own assessments give away nothing about a hidden field.** `complianceResult` is public,
  and its `inputHash` covers the whole of `productGroupData`, so a reader of the public view could guess a
  hidden value and check the guess against it. `redact_passport` leaves the hash out of every view, and the
  one in `receipt` out of all but an authority's. A note in `complianceResult` or `lintResult` names the
  field it is about, and is now shown only to who may see that field: the public view said that a battery
  was in its second life, while it hid `batteryStatus`. An SD-JWT VC carries neither of the two hashes and no
  note about a hidden field, not even concealed. So the `receipt` in one is no evidence for an audit: take
  that from an authority's view or the stored passport. `dpp_domain::access::without_revealing_details` does
  the same for any other text made for every reader.
  `filter_by_audience` takes both out when it withholds product data itself, so a view that is already
  signed passes through it unchanged. A passport published before keeps what its signature covers, until a
  new version replaces it: serve the view that was signed, because one made again from the stored passport
  no longer matches its signature. The lint notice that a payload could not be read no longer repeats the
  error, which can quote a value; `ProductGroupData::Unread` still holds it. (#965)

- **An SD-JWT VC no longer carries the passport's signatures and seal.** `sd_jwt_vc::issue` concealed them
  as conformity evidence, which an authority may be shown. A signature contains the text it signs, so the
  authority could read the data of a single battery in it, such as its state of health, which it may not
  see. The credential has a signature of its own. (#965)

- **A task item keeps its granularity under the older name.** The registry's dashboard API renamed
  `granularityLevel` to `granularity` in 2.0.0, and the Commission's API Integration Guide v1.1 still
  shows the older one, which `SubmissionItemData` dropped without a word. It reads both now. (#943)

- **A temporary copy of the key store that cannot be removed is named in the log.** A save
  writes the store to a file beside it first. When that file could not be removed again,
  nothing said so, and a copy of the store stayed, whole or cut short, under the passphrase
  it had. (#932)

- **`GhostSeal` answers a payload hash of any text.** It cut the first eight bytes off and
  panicked when that fell inside a character of several bytes. (#932)

- **A key revoked between two reads is no longer published.** `build_did_document` and
  `build_issuer_metadata` asked the key backend for the current key and then for the archived ones. A
  revocation between the two gave a document that listed the revoked key and not its successor, until it was
  made again. (#908)

- **A registry reply that contradicts itself is no longer read as a registration.**
  `RegistryTask::succeeded` looked only at the result of a finished task, so `status` `ERROR` with
  `outcomeResult` `SUCCEEDED` answered `Some(true)`. A status and a result that contradict each other now
  answer `None`, as an unknown result does. No published reply has this form. (#913)

- **An AAS export with a character no AAS document can hold is refused.** The AAS metamodel takes only
  the characters XML 1.0 can write (constraint AASd-130). A passport can hold others, such as a control
  character pasted into a name, and the export wrote them out: a document that every published AAS schema
  refuses. `build_aas_environment`, `build_aas_from_passport` and `build_unsold_goods_environment` now
  answer `AasError::UnwritableCharacter` with the name of the element and the character. The passport
  stays valid. (#914)

- **An AAS export with a value longer than AAS allows is refused.** AAS takes at most 2000 characters in
  an identifier, in the key of a reference and in the value of an asset identifier (revisions 3.1 and 3.2
  take 2048). A passport can hold a longer web address, link, DID, serial or batch, and the export wrote
  it out: a document that the 3.0 schema refuses. So did a `globalAssetId` or an id that passes the limit
  only with what is put around the asset value. `build_aas_environment`, `build_aas_from_passport` and
  `build_unsold_goods_environment` now answer `AasError::ValueTooLong` with the name of the element and the
  length, and `AssetIdentity::validate` does for a value that is too long by itself. Nothing is cut, and
  the passport stays valid. (#935)

- **The AAS export writes no reference to a blank web address.** An empty `didWebUrl`, or an empty
  repair, due diligence or disassembly address, became a `ReferenceElement` with an empty key, which
  every published AAS schema refuses. A blank address now has no element, as a blank serial or batch has
  none. (#935)

- **The warming factor of HFC-245fa is that of the IPCC's sixth report.** `gwp_factors::by_name` gave
  858, which is the figure of the fifth report, beside figures that are all of the sixth. Table 7.SM.7
  gives 962. Nothing in this workspace calls the function; a footprint a caller computed from it for
  this gas was 11 % too low. (#916)

- **The detergent schemas state the biodegradability rule as the act has it.** They said that no
  surfactant is exempt and that `biodegradable: false` makes a product non-compliant. Regulation (EU)
  2026/405 exempts active substances used as disinfectants on conditions (Art. 4(2)), and the rule
  applies from 23 September 2029. The weight ranges of surfactants are those of Annex V of that act, not
  Annex VII. Only descriptions changed, in versions 1.0.0 to 1.2.0. (#902)

- **The AAS export no longer drops what an audience may see.** Textile left out twelve fields, electronics
  four, the manufacturer eight and every group its facility; a battery its expected lifetime and its
  state of health. The unsold-goods export did not say that a figure is an estimate, that the weight
  includes packaging, how the goods were treated, why in detail, or for which undertakings. A typed
  mapper now adds each field it does not write by hand, and a test compares every group with what its
  audience is shown. A blank serial or batch is no element, and members whose name cannot be an
  `idShort`, as in an identifier of an unknown scheme, are kept as text in `otherMembers`. A battery's
  documents, contacts, use history and two legacy figures stay out on purpose, because they are not
  technical data. (#886)

- **Plugins refuse what their schema refuses.** Construction, detergent, furniture, steel and toy took
  any text where the schema lists values, and textile a fibre without a name. A homepage left out of
  `Cargo.toml` is none and not an empty one. (#887)

- **Content negotiation reads `Accept` as RFC 9110 has it**: `q` in either case and at any place, media
  types in either case, and a quoted parameter value as one text. A resolver address with a query, a
  fragment or no host is refused before a QR code is printed with it. (#886)

- **Recycled content is checked for the metals a cell may have.** NiMH and NiCd usually contain cobalt,
  and `solid-state` does not name the electrodes, so a share declared for these is no contradiction. A
  share below the minimum is a warning where the chemistry does not say that the battery contains the
  metal. An unknown key in `RecycledContentInputs` is refused, so that a misspelled share is not taken
  for one left out. (#887)

- **A registration proof dated at the end of the calendar no longer panics.** An address with a space,
  a control character or a backslash is not registered. (#886)

- **A combined-nomenclature entry of one character is refused, and no longer panics.** (#887)

- **A back-up copy keeps the rule about fields that were left out**, as every other store does. (#887)

- **`did_for` reads a base address in any case and drops the user part**, and the credential context
  defines `custom`. (#886)

- **Two examples ended in an error for whoever ran them.** `just check` and CI run every example now.
  The README of `dpp-plugin-sdk` says what makes the build write a `.wasm` file. (#887)

- **`SubmissionOutcome` reads every value of the Commission's task status.** The registry's
  OpenAPI of 18 December 2026 (*DPP Activity Dashboard Service API* 2.0.0) gives a task a
  `status` of `PENDING`, `PROCESSING`, `COMPLETED` or `ERROR`, and a finished task an
  `outcome.outcomeResult` of `SUCCEEDED` or `FAILED`. `COMPLETED` and `ERROR` were not known,
  so they came back as `Unrecognised`, which is not terminal, and a caller polling on `status`
  never stopped. The enum gains `Pending` (not terminal), `Completed` and `Error` (both
  terminal). `Completed` is deliberately not `Success`: a `COMPLETED` task can carry an
  `outcomeResult` of `FAILED`, as the specification's own example does, and `Error` is a failure
  of the task rather than a refusal of the passports, so it is not `Failure` either. A value
  outside these still reads as `Unrecognised`. (#862)

- **Typed product-group reads normalize integral decimal and exponent numbers.** JSON Schema
  draft-07 §6.1.1 treats `7.0` and `7e0` as integers, but serde's fixed-width unsigned fields
  refused them after schema validation. Typed reads now convert exact integral floats within
  2^53 − 1 to integer JSON numbers; fractions and larger magnitudes remain floats, while negative
  values become signed integers that unsigned fields refuse. Input parsing accepts and stores an
  integral spelling as an integer, as the schema already allows. RFC 8785 already canonicalizes
  `7.0` as `7`, serialization is unchanged, and the recursive walk is bounded by serde_json's
  parse limit; `f64` fields are unaffected. (#838)

- **A wrong GS1 check digit no longer makes a schema-valid signed passport unreadable.** A
  wrong GLN is read as `ActorIdentifier::Gs1Unverified`, retains its wire members, and fails
  `validate()` at every write gate. `ProductIdentifier` and GTIN deserialization remain strict;
  if a known product group's payload passes its recorded schema but its typed read fails,
  `Passport::from_stored` keeps the tagged payload as `ProductGroupData::Unread` with the typed
  error reason. It serialises unchanged, is refused at first publish, and typed checks answer
  not evaluated rather than passing vacuously. No schema or core-written identifier changes.
  (#840)

- **The battery plugin treats a key holding `null` as absent when it looks for barred fields.**
  A passport carrying `"carbonFootprintDeclaration": null` was flagged as stating the
  declaration, though the publish gate already reads `null` as nothing. The plugin now agrees
  with the gate. (#839)

- **`check_web_url` and `is_absolute_web_url` refuse a URL whose host is empty.** `https://@/x`
  and `https://user@/x` have user information and no host, and `https://:443/x` has a port and
  no host, so each named nothing to resolve but passed because the authority was not empty. The
  host is now taken as the authority after its last `@`, without a trailing `:port`, and an
  empty one is `WebUrlRejection::NotAnAbsoluteWebUrl`. A stored identification link with such a
  URL is refused on read like any link without a host. (#829)

- **`Passport::validate` checks the facility's and the responsible operator's country codes.**
  `facility.country` and `responsibleOperator.operator.country` are documented as ISO 3166-1
  alpha-2 codes, but nothing checked them, so a passport could be written with `"UK"`, `"de"`,
  `"DEU"` or `"EU"` and nothing refused it until the battery projection met the code. Each is
  now checked against the assigned set, as `manufacturer.country` already is, and a failure is
  reported at its own JSON pointer. The check runs at write time only: a stored record with an
  unassigned code still reads. (#823)

- **The instrument catalog fixes a battery passport at item level.** Batteries are not
  under ESPR, so Art. 9(2)(d) does not leave the level to a delegated act: Art. 77 of
  Regulation (EU) 2023/1542 gives each LMT battery, each industrial battery with a capacity
  greater than 2 kWh and each electric vehicle battery its own passport (77(1)), owed from
  18 February 2027, with information specific to the individual battery (77(2)) and a unique
  identifier (77(3)), a new passport to a battery prepared for re-use, repurposed or
  remanufactured (77(7)), and ends it when the battery has been recycled (77(8)).
  `InstrumentCatalog::granularity_for("battery")`
  now returns `Some(Granularity::Item)` and the binding cites those paragraphs, where it
  returned `None`. The ESPR product groups still return `None`, and `serial_number` stays
  advisory. (#802)

- **`graph::check_edge` measures a sub-assembly on its longest path, whatever the order of
  its components.** The walk marked each component visited the first time it met it, so a
  component reached first by a short path was never measured again through a longer one:
  the same graph was refused or accepted depending on the order of an adjacency list, and a
  sub-assembly deeper than the cap could be nested. A reachable `parent` was also reported
  as `DepthExceeded` when a deeper branch was walked first or when it sat past the cap,
  although the documentation said `Cycle` takes priority. A reachable `parent` is now
  always `Cycle`, at any depth, and otherwise depth is the longest path down from the
  child. The walk still visits each component once, so its cost stays linear in the size of
  the sub-assembly. (#745)
- **`ElementString::parse` refuses a value its AI does not allow, as `DigitalLink::parse` does.**
  It checked each AI value's length, but not its characters or check digits, so an element
  string such as `010950600013435221SN-000000]d01` parsed, and the link it built was then
  refused by `DigitalLink::parse`: AI 21 allows only CSET 82, and `]` is outside it. Both
  readers now hold every value to one shared check and refuse it with the same error. An
  element string whose values GS1 allows parses as before; one with a value it does not
  allow now returns an error where it parsed. A pre-defined-length value is also counted in
  characters, as GS1 counts it: one that held a multi-byte character was cut by byte count,
  and `ElementString::parse` panicked on it. `ElementString::to_digital_link` also refuses a
  link that carries AI 235 with AI 22, 10 or 21, which GS1 defines no link for and
  `DigitalLink::parse` already refused, where it built a link that could not be read back.
  (#776)
- **Battery and electronics schemas declare the format of each date field the typed model
  reads as a date or a timestamp.** A plain string with no format let `yesterday` and
  `2026-01-01` through as the `recordedAt` of a battery operating condition or
  state-of-charge reading, and as electronics `firmwareUpdateUntil`, although the typed
  model refuses both. The pattern on battery `placedOnMarketDate` and
  `expectedLifetime.putIntoServiceDate` let through `2026-02-30`, a day that does not
  exist. A document could therefore pass validation and then fail to deserialise as the
  typed data. Battery v2.11.0 declares `date` on the two dates and `date-time` on each
  `recordedAt`; electronics v1.6.0 declares `date-time` on `firmwareUpdateUntil`. No field
  changes shape. Earlier versions are unchanged, and a pass-through lens reads a document
  written against v2.10.0 or v1.5.0 forward, since a value the new format refuses could not
  have been read as the typed data under the earlier version either. (#777)
- **`ElementString::parse` enforces the dictionary's `req=` and `ex=` AI pairing rules.**
  Missing required AI groups and mutually exclusive AIs are refused with errors naming the
  involved identifiers; `+` groups, repeated `req=` attributes and digit-wildcard patterns
  are read from the vendored GS1 dictionary. (#780)
- **`RegistrationPayload::validate` accepts a back-up URL whose scheme is not lower case.**
  It refused `HTTPS://backup.example.com/dpp/abc.json` with `InsecureBackupUrl`, although
  RFC 3986 §3.1 reads scheme names case-insensitively and a back-up URL is a locator the
  registry fetches. The `https://` scheme is now accepted in any letter case and the value
  is kept as stated; `http://` in any case is still refused. The unique product identifier
  is compared as a string, and still must start with a lower-case `https://`. (#833)

- **Each product group plugin declares the schema versions it accepts.** All eleven declared every
  version from 1.0.0 and refused each one older than `productIdentifier`, which they require. The
  lower bound is now the first version a plugin accepts: 2.7.0 for battery, 1.4.0 for electronics,
  1.3.0 for furniture and textile, 1.1.0 for mattress and tyre, 1.2.0 for the other five. (#875)

- **The text of `PluginError::ValidationErrors` can be read.** It lists each failure as
  `field: message (code)`, where it printed the Rust type. (#875)

- **A battery whose placing date stands only on the passport is assessed under the right law.** The
  battery plugin read the date from the battery data alone. With the date on the passport and not
  repeated in the data, it left out the recycled-content check of Art. 8 of Regulation (EU)
  2023/1542 and reported that the date was missing. It now takes the date its host gives, and
  refuses a battery whose data states a different one, as `BatteryData` does. (#878)

- **The electronics plugin accepts a repairability score.** Since schema 1.1.0 the score is an object,
  and the plugin asked for a number, so it refused every passport that stated one. It now reads
  `overall`. (#883)

- **The steel plugin reports its carbon figure in kilograms.** The schema states tonnes of CO₂e per
  tonne of steel, and the metric `co2e_score` is in kilograms, so 1.8 t was reported as 1.8 kg. (#883)

- **A battery that owes no passport is not told that its publishing will be refused.** The battery
  plugin listed the content of Annex XIII as missing, and said so of batteries a first publish does
  not ask for it: an industrial one of at most 2 kWh, and any placed on the market before 18 February
  2027. The plugin and `Passport::check_mandatory_content` now ask one function,
  `passport_scope::shown_to_owe_no_passport`. An industrial battery placed before that day is no longer
  asked for its capacity either, because no capacity makes it owe a passport: `passport_scope` answers
  `NotYetBinding` for it, where it answered `CapacityUnknown`. (#884)

- **A compiled plugin does not name the folders of the machine that built it.** `just build-plugins` and
  `just build-plugin` replace them. (#883)

## [0.25.0] - 2026-12-07

### Breaking

- **`KeyStore::open` and `KeyStore::open_and_migrate` no longer make a store.** A path with
  no file was opened as a new, empty store, so a mistyped path or a volume that was not
  mounted came up empty, and a caller that generates a key when none is found signed from
  then on under a new identity. Both now refuse such a path with the new `KeyStoreMissing`,
  recovered with `error.downcast_ref::<KeyStoreMissing>()`, which names the path. The new
  `KeyStore::create` makes a store and writes it at once, empty, and refuses a path where
  anything already is, a symlink included, so it never replaces a store and its keys.
  **Migration:** call `KeyStore::create` where a store is first made, and keep `open` or
  `open_and_migrate` for a store that exists. (#719)

- **`sd_jwt_vc::verify` takes `VerifyOptions`.** The final argument is required to set the
  clock-skew leeway and verifier audience. A present `aud` must name that audience, or the
  token is refused; a token with `aud` is refused when no audience is configured. **Migration:**
  append `VerifyOptions::new()` to an existing call to retain default verification for
  credentials without `aud`, and use `.for_audience(...)` for credentials that carry it. (#693)

- **Signing and publishing take a `KeyBackend`, not a `KeyStore`.** `jws::sign`,
  `jws::sign_typed`, `jws::verify`, `build_did_document`, `build_issuer_metadata`,
  `sd_jwt_vc::issue` and `sign_access_credential` take `&dyn KeyBackend`, and
  `LocalIdentityService::new` takes `Arc<dyn KeyBackend>`, so a key that never leaves a
  device or a service can sign without the code that signs changing. A caller that passes
  `&KeyStore` or `&Arc<KeyStore>` compiles as before. The one exception is
  `Arc::clone(&store)` handed straight to `LocalIdentityService::new`, whose type is now
  inferred from the parameter: write `Arc::<KeyStore>::clone(&store)`. `KeyEntry::sign`
  returns `SignError`. Its `Revoked(KeyRevoked)` is the error it returned before, and
  `Backend(String)` is a signer that failed; the `Removed` and `StoreClosed` it also has are
  in the entry on `KeyEntry::is_revoked`. `CoseError` and `SdJwtError` gain
  `Signing(String)` for `Backend`, and `jws::sign_typed_with` still returns a revoked key's
  own `KeyRevoked`, so `downcast_ref::<KeyRevoked>()` keeps working. `KeyEntry` and
  `LocalIdentityService` now hold a trait object, so neither is `UnwindSafe` or
  `RefUnwindSafe` any more, and a caller that moves one into `catch_unwind` has to wrap it in
  `AssertUnwindSafe`. `KeyStore::generate_key_with` and the rotations now refuse a key id
  that contains `#archived-`, which is how an archived key is named: a current key by that
  name was left out of the listing and read as an archive of another key. (#646)

- **`build_did_document` no longer creates a missing signing key.** It now returns an
  error when `key_id` is absent. During application startup, before constructing the
  identity service or serving the DID document, create the issuer's key only when the
  store holds none: `if !store.has_key(key_id) { store.generate_key(key_id)?; }`.
  `generate_key` replaces an existing key without archiving it, so calling it on every
  start discards the issuer key, and every signature made with it stops verifying. (#689)

- **Verification takes a `PublicKey`, not base64 text.**
  `jws::verifier::verify_jws` takes `&PublicKey`, a validated key that carries the
  algorithm it is used under. Build the key once with
  `PublicKey::from_bytes(KeyAlgorithm::Ed25519, &raw)` or `PublicKey::from_jwk(&jwk)`,
  and pass `&key` where a base64url string was passed. A key that is not a point on
  the curve is refused when it is built, not when a signature is checked against it.
  (#586)

- **`jws::verifier::verify_jws` returns `Result<(), JwsError>`, not
  `anyhow::Result<bool>`, and `verify_jws_with_payload` returns
  `Result<Vec<u8>, JwsError>`, not `anyhow::Result<Option<Vec<u8>>>`.** A valid signature
  returns `Ok`; a refusal returns a distinct error for a malformed compact form, a JSON
  serialization given to `verify_jws`, a JSON serialization that is not a flattened JWS the
  verifier reads, bad signature base64, signature length, a refused header (carrying its
  `HeaderRefusal`), a signature that does not verify, or a signed payload that is not
  base64url. **Migration:** handle `JwsError::SignatureDoesNotVerify` as the ordinary
  invalid-signature outcome, and handle the other `JwsError` variants as verification
  failures. `is_payload_decode_error` is removed; match `JwsError::BadPayload` instead.
  `header_refusal` remains available for callers that inspect a header without verifying
  its signature. (#688)

- **`resolve_verification_key` returns `Option<PublicKey>`.** It returned the base64url
  `x` of the verification method's JWK. Pass the returned key to `verify_jws` as it
  is, or call `as_bytes()` or `jwk()` where the text was used. It also returns `None`
  when the JWK's `x` is not a point on the curve, and when the JWS names an algorithm
  other than the key's (`EdDSA` or `Ed25519`), even where the JWK declares no `alg`.
  Before, such a token resolved to the key and was refused by `verify_jws`. Treat
  `None` as the answer for those tokens. (#586)

- **Invalid keys are refused where they are read.** `PublicKeyInfo::thumbprint_uri` and
  `build_did_document` now refuse a recorded public key that is not a point on its curve,
  with an error, where they derived an identifier from its bytes before, and
  `build_issuer_metadata` leaves such a key out of the set it publishes, and returns
  `None` when the current key is one and is not revoked. A Holder key in `cnf` that is
  not a point is refused as `SdJwtError::UnsupportedHolderKey`, where it was refused as
  `HolderKeyMismatch` or as a bad signature before. Keys a store generates are always
  points, so no stored key is affected unless the store was edited by hand. Migration:
  none. (#586)

- **`DigitalLink::parse` returns `MissingPrimaryKey` for a path with no primary key.**
  A URI whose path names no GS1 primary key returned `MissingGtin`, with the message "URI is
  missing the '/01/' GTIN segment", which is wrong for a link meant to carry, say, an SSCC.
  `MissingGtin` is still returned by `ElementString::to_digital_link` when no AI 01 is present,
  and its message now says that.
  **Migration:** a caller that matches `DigitalLinkError::MissingGtin` from `DigitalLink::parse`
  must match `DigitalLinkError::MissingPrimaryKey` instead. (#722)

- **`sd_jwt::holder_key_confirmation` takes a `PublicKey`.** It took the raw key bytes.
  Migration: `holder_key_confirmation(&PublicKey::from_bytes(KeyAlgorithm::Ed25519,
  &raw)?)`, or `holder_key_confirmation(&entry.public_key())` for a key the store holds.
  (#586)

- **The raw-byte key methods on `KeyAlgorithm` are removed.** `public_key_jwk`,
  `jwk_thumbprint`, `thumbprint_uri` and `published_jwk` took the key bytes. Migration:
  call `jwk()`, `thumbprint()`, `thumbprint_uri()` and `published_jwk()` on a
  `PublicKey`. The thumbprint and the JWK of an Ed25519 key are unchanged. (#586)

- **`KeyEntry` no longer exposes its key material.** The public `signing_key` and
  `verifying_key` fields are removed. Migration: `entry.public_key()` for the public
  half and `entry.sign(message)` for a signature. `fingerprint` stays public; `revoked` is
  `is_revoked()`, as the entry on loaded keys says. (#586)

- **`KeyEntry::algorithm` is a method, not a field**, since a writable copy could
  disagree with the key material it describes. Migration: read `entry.algorithm()` where
  you read `entry.algorithm`. (#587)

- **`sd_jwt_vc::Issuance::holder_key` takes a `PublicKey`.** It was
  `Option<[u8; 32]>` and is now `Option<&PublicKey>`. Migration:
  `holder_key: Some(&holder.public_key())`. (#586)

- **`sd_jwt_vc::verify` takes a `PublicKey`.** The second argument was the base64url
  key. Migration: pass the `PublicKey` built as above. (#586)

- **`verify_snapshot_bound` takes a `PublicKey`.** It is re-exported as
  `dpp_vc::verify_snapshot_bound`, and its second argument was the base64url key.
  Migration: pass the `PublicKey` built as above. (#586)

- **`dpp_rules::bundle::JwsVerify::verify` replaces `verify_eddsa`, and
  `verify_bundle` takes a `PinnedKey`.** `PinnedKey { alg, public_key_b64 }` pins
  the publisher key together with its JOSE `alg` identifier, so the algorithm can
  change by re-pinning. `verify_bundle`'s second argument was the base64url key.
  `verify_bundle` refuses a manifest whose protected header `alg` is not exactly the
  pin's `alg`, as `BadSignature`, before the verifier runs. An implementer of
  `JwsVerify` must verify under exactly `key.alg`, and should refuse a mismatched
  header too. Migration for an implementer: rename `verify_eddsa(jws, public_key_b64)`
  to `verify(jws, key)`, read the key from `key.public_key_b64`, and return `Err` for
  an `alg` you do not implement. Migration for a caller: pin under the identifier your
  publisher writes, which `dpp-crypto` writes as `EdDSA`, and pass
  `&PinnedKey { alg: "EdDSA", public_key_b64: &key }` where `&key` was passed. (#592)

- **`dpp_vc::jose` verifiers take the audience, and the SD-JWT verifiers take a Key Binding
  decision.** Every verifier (`verify_credential`, `verify_presentation`,
  `verify_credential_sd_jwt`, `verify_presentation_sd_jwt`, `UnverifiedEnvelope::verify` and
  `VerifiedPresentation::verify_credentials`) takes a `VerifyOptions` where it took
  `now: Option<i64>`: `VerifyOptions::new().at(now).for_audience(audience)`. RFC 7519 §4.1.3
  says a JWT whose `aud` does not name the principal processing it "MUST be rejected", so a
  token whose `aud`, a string or an array of strings, does not name the audience is refused
  (`JoseError::AudienceMismatch`), so is one that carries `aud` when no audience is given,
  and so is an `aud` of another shape (`JoseError::MalformedAudience`). It applies to the
  processed payload of a `vc+sd-jwt` and `vp+sd-jwt` and to every envelope. The SD-JWT
  verifiers, `UnverifiedEnvelope::verify` and `VerifiedPresentation::verify_credentials` also
  take a `&KeyBindingRequirement`, with no default, because RFC 9901 §9.5 says "Verifiers
  MUST decide whether Key Binding is required for a particular use case before verifying a
  credential". `NotRequired` ignores a Key Binding JWT the token carries (§7.3 steps 3 and
  4). `Required(KeyBindingPolicy)` applies §7.3 step 5 through
  `SdJwt::disclosed_payload_with_key_binding`, with the Holder key in the `cnf` of the
  processed payload, and refuses a token with no Key Binding JWT
  (`JoseError::KeyBindingMissing`), as it does a `vc+jwt` envelope, which cannot carry one,
  or one that fails a check (`JoseError::KeyBindingRefused`). Migration: pass `VerifyOptions::new()` for `None` and
  `VerifyOptions::new().at(now)` for `Some(now)`, and `&KeyBindingRequirement::NotRequired`
  where a token carries no Key Binding JWT. A caller whose tokens carry `aud` passes the
  audience it identifies as. (#637)

- **`ProductGroupAccessPolicy::from_catalog` is removed.** It was deprecated since 0.17.0 and
  has no caller outside tests. It filtered a passport by the catalog's single, unversioned
  disclosure map, so the classes applied could postdate the signatures the passport carries.
  **Migration:** use `ProductGroupAccessPolicy::for_schema_version`, which reads the classes
  from the schema version the passport declares. (#721)

- **`sign_credential_sd_jwt` and `sign_presentation_sd_jwt` take an optional holder key.**
  A new last argument, `Option<&PublicKey>`: when given, the payload carries `cnf` naming it
  as `dpp_crypto::sd_jwt::holder_key_confirmation` writes it (VC-JOSE-COSE §4.1.3, RFC 7800
  §3.2). `cnf` stays in the clear. A document that already carries `cnf` is refused with a
  key (`JoseError::ConfirmationClaimPresent`). Migration: pass `None`. (#637)

- **`dpp_vc::jose` signers refuse an `iat` that is not a number.** RFC 7519 §4.1.6 makes
  `iat` a NumericDate, and the signers refuse one that is not, as
  `JoseError::MalformedTemporalClaim`, as they refuse `exp` and `nbf`. Verification still
  does not read `iat`, so the W3C suite's credentials, which carry it as a date string,
  verify. Migration: sign a number. (#637)

- **`JoseError::KeyBindingUnsupported` and `JoseError::DisclosedCriticalClaim` are removed.** A token
  that carries a Key Binding JWT is no longer refused for it: it is read as an SD-JWT when
  Key Binding is not required, and checked when it is. A claim among `iss`, `aud`, `exp`,
  `nbf` and `cnf` that arrived in a Disclosure is no longer refused for the way it travelled:
  RFC 9901 §9.7 puts the duty not to make it selectively disclosable on the Issuer, and §7.1
  step 6 has the verifier check it in the processed payload, so a disclosed `exp` in the
  past is refused as expired when the verifier is given a `now`, as one in the clear is,
  and a disclosed `aud` entry is part of the `aud` the audience is compared with. The
  signers still refuse to conceal those five. (#637)

- **`JoseError::KidNotAbsolute` carries the `kid` as text, and `VerifiedSign1` is no longer
  `Eq`.** Only a signer raises `KidNotAbsolute` now (see Changed), and always with the `kid` it
  was given, so its field is a `String` where it was an `Option<String>`. Migration: match
  `KidNotAbsolute { kid }` and use `kid` as text. `dpp_crypto::cose::VerifiedSign1` carries
  the CWT claims, whose times are floating-point numbers, so it is `PartialEq` and no longer
  `Eq`. (#633)

- **A revoked key signs nothing.** `KeyEntry::sign` refuses a key whose `revoked` flag is
  set, with a `KeyRevoked` that names its fingerprint and `KeyStore::revoke_and_rotate`,
  returned as `SignError::Revoked` (see the entry on `KeyBackend`). Every signature
  `dpp-crypto` makes passes through it, so `jws::sign`, `jws::sign_typed`,
  `jws::sign_typed_with`, `cose::sign_sign1` (`CoseError::KeyRevoked`) and
  `SdJwt::present_with_key_binding` (`SdJwtError::KeyRevoked`) refuse one too, and so do
  the `dpp-vc` signers built on them; `jws::verify` refuses to
  verify under one. Before, a revoked current key went on signing, whatever the published
  documents said. Migration: handle the `Result` where `KeyEntry::sign` is called, with `?`,
  or with `expect` for a key that is not revoked, such as one from `from_private_jwk`. A
  store's own calls never leave its current key revoked; a store whose file does is given a
  current key that signs by `revoke_and_rotate`. (#623)

- **`sd_jwt_vc::Issuance` has a `status` field, and `verify` reads the reference
  more closely.** `status` is an `Option<&StatusReference>`, the reference an issued
  credential carries to its entry in a Token Status List. **Migration:** add
  `status: None` to each `Issuance` literal to issue as before. `sd_jwt_vc::verify`
  refused a `status` that was not an object; it now also refuses one whose
  `status_list` is not an object of a non-negative integer `idx` and a non-empty
  string `uri`, as `SdJwtVcError::MalformedStatus`. (#654)

- **`sd_jwt_vc::Issuance` has an expiry, and a credential has to be able to end.** It
  gains `expires_at: Option<i64>`, written as `exp`, and `not_before: Option<i64>`,
  written as `nbf`. `issue` refuses a credential with neither an `exp` nor a `status`
  reference as `SdJwtVcError::Unbounded`: it would verify until its key is revoked,
  whatever happens to the passport it came from. It also refuses an empty window, an
  `exp` that is not after `iat` or an `nbf` that is not before `exp`, as
  `SdJwtVcError::EmptyValidityWindow`. **Migration:** set `expires_at` to the instant the
  credential should stop verifying, or give it a `status` reference, and set
  `not_before: None` to write no `nbf`. A credential issued before this change has
  neither and still verifies, so issue it again. (#659)

- **A second `KeyStore::open` of one file is refused.** `KeyStore::open` and
  `open_and_migrate` take an exclusive lock on `<store file>.lock`, beside the store, and
  hold it until the handle is dropped or the process ends. A second open of the same file,
  from this process or another, fails at once with `KeyStoreLocked`, which names the lock
  file and is read with `error.downcast_ref::<KeyStoreLocked>()`; nothing waits or retries.
  Before, two handles on one file lost each other's writes: each save replaced the file with
  that handle's own map, so a key the other had generated or rotated was dropped, and a key
  revoked through one went on signing through the other. **Migration:** a caller that opened
  one file twice drops the first handle before the second open, or shares one handle, such
  as an `Arc<KeyStore>`. A host whose restart overlaps the old process retries the open.
  The directory of the store must now exist when it is opened, where a missing one failed at
  the first save; and a platform that cannot lock files refuses the open, since an unlocked
  store is the defect. The store file is resolved before it is locked, so a relative path, an
  absolute one, a `..` and a symlink to the file are one store, and the handle saves through
  the resolved path: a save replaces the file a symlink points at, where it replaced the
  symlink. A store file cannot be named `*.lock`, which is the name of a lock file, and such
  a path is refused when it is opened. The lock file stays in place after the handle is dropped. A build
  older than this one takes no lock, so it can still open the file beside a newer build and
  save over it: never run one against a file a newer build has open. (#624)

- **`dpp_registry::EuRegistryErrorKind` is `Copy`.** It derives `Copy` beside `Clone`, so a
  non-`move` closure that used a value of it now captures it by reference where it moved
  it. Migration: none for code that does not depend on the move. (#663)

- **`VerificationResult` gains `RevocationIndeterminate` and `NotYetValid`.** A credential
  that declares a revocation status the check cannot answer is `RevocationIndeterminate`,
  where it was `Revoked`: no status list was supplied, or the list cannot answer for its
  entry, because the entry's `statusPurpose` is not `revocation`, or its index is missing,
  not a number, or out of range. `Revoked` now means only that the status bit is set. A
  credential whose `validFrom` is later than the time it is checked at is
  `NotYetValid { valid_from }`, where it was `MalformedCredential`. Neither variant is
  valid, so `is_valid()` is false and a caller refuses both as it refuses `Revoked` and
  `Expired`; the fail-closed policy is unchanged. **Migration:** a `match` on
  `VerificationResult` needs an arm for each new variant. A caller that tested for
  `Revoked` to catch an unavailable status list also tests for `RevocationIndeterminate`,
  and a caller that matched `MalformedCredential` for a future `validFrom` matches
  `NotYetValid` instead. (#699)

- **`VerificationResult::InvalidSignature` and `MalformedCredential` carry a reason, not
  prose.** `InvalidSignature` carries the `AuthenticationFailure` that
  `authenticate_access_credential_with_reason` already returns, and `MalformedCredential`
  carries the new `#[non_exhaustive]` `MalformedCredentialReason`, whose variants are
  `MissingCredentialType` and `UnreadablePayload { reason }`. Both reasons implement
  `Display` with the sentence the variants carried before, so a caller that printed it
  prints the same text. **Migration:** a pattern that bound the `String`, such as
  `InvalidSignature(message)`, binds the reason instead, and a caller that matched on the
  text matches on the variant; `message.to_string()` gives the old text. (#724)

- **A `KeyEntry` signs only while its store still publishes its key, and `KeyEntry::revoked`
  is now `KeyEntry::is_revoked()`.** A store shares each key's state with every entry it hands
  out for it, so an entry loaded before a change follows it. Once `revoke_and_rotate`
  returns, an entry of the revoked key refuses with `SignError::Revoked` at its next `sign`;
  before, it kept the flag it was loaded with and went on signing under a key verifiers no
  longer accept. An entry of a key that `generate_key` replaced with no archive left refuses
  with the new `KeyRemoved` (`SignError::Removed`). An entry of a key that could still sign
  when its `KeyStore` was dropped refuses with the new `KeyStoreClosed`
  (`SignError::StoreClosed`), because the store's lock no longer stops another handle from
  revoking the key; a `MemoryKeyStore`'s entries keep their state when it is dropped. A
  hygiene `rotate_key` or `archive_key` keeps the key published, so its entries keep signing.
  `CoseError` and `SdJwtError` gain `KeyRemoved` and `KeyStoreClosed` variants. The public
  `revoked` field, which any holder could set back to `false`, is gone. **Migration:**
  replace `entry.revoked` with `entry.is_revoked()`; handle the new variants where you match
  `SignError`, `CoseError` or `SdJwtError`; and keep a `KeyStore` open for as long as its
  entries sign. A `KeyBackend` that builds its entries with `KeyEntry::from_signer` refuses a
  revoked or replaced key where the key is kept, since such an entry carries the flag it was
  given. (#720)

- **A `JadesError` variant can no longer be cast to an integer.** The enum gains
  `NotADigitalSignatureAlgorithm` and `InvalidCertificateEncoding`, which carry fields, so a
  cast such as `JadesError::EmptyCertificateChain as u8` no longer compiles. New variants
  also come before `EmptyCertificateChain` and `EmptyThumbprint`, so the values such a cast
  gave would have moved. **Migration:** match on the variant. (#711)

### Added

- **`dpp_vc::token_status_list::sign_status_list_token` signs a Status List Token.** A
  status issuer that publishes its own list, the one an SD-JWT VC from `sd_jwt_vc::issue`
  refers to, no longer assembles the JWT of draft-ietf-oauth-status-list-21 section 5.1
  itself. It takes a `&dyn KeyBackend`, a key id, a `TokenStatusList` and a
  `StatusListIssuance` (`uri`, `issued_at`, and `expires_at` and `ttl` as options), and
  writes the protected header `typ`, `alg` and `kid` (the key's thumbprint URI, as
  `sd_jwt_vc::issue` writes it) over the claims `sub`, `iat` and `status_list`, with `exp`
  and `ttl` only where they are set. It signs under whatever algorithm the key has
  (Ed25519, P-256, P-384 or P-521), reads no clock, and refuses an empty `uri`, which no
  credential could name; an `exp` that is not after `iat`, so the token is expired when it
  is issued (`EmptyValidityWindow`); and a zero `ttl`, which `StatusListToken::verify`
  refuses. A signed token passes `StatusListToken::verify` and reads back each entry as
  set, for 1, 2, 4 and 8 bits under each algorithm. The draft's own example list, signed
  under ES256, and its Appendix C lists, signed under Ed25519, read back as the draft
  gives them. `TokenStatusListError` gains `Signing` and `EmptyValidityWindow`.
  `TokenStatusList::from_bytes` refuses a list larger than `MAX_DECODED_BYTES`, as `new`
  does, and `from_encoded_within` reads a budget above it as `MAX_DECODED_BYTES`. The
  accepted tokens of the `status-list-oracle.yml` corpus are now signed this way,
  so `@owf/token-status-list` reads what this crate writes. Hosting the token stays the
  host's, and no conformance is claimed to the draft. (#728)

- **`did_web_document_url` turns a `did:web` DID into the URL of its DID document.** It is
  pure, and applies the resolution steps of the W3C Credentials Community Group's
  *did:web Method Specification*: `did:web:example.com%3A3000:user:alice` gives
  `https://example.com:3000/user/alice/did.json`, and a DID with no path gives
  `/.well-known/did.json`. For the host and port forms it inverts `did_for`. It returns
  the new `DidWebUrlError` for a DID the method does not allow: not `did:web`, no host, a
  character outside the DID identifier alphabet, a `%` escape other than the port's colon,
  a host that is not a domain name, an IP address (which the specification forbids, and
  which includes `127.1` and `2130706433`, spellings a URL parser reads as IPv4), a port
  outside 1 to 65535, and an empty, `.` or `..` path segment. A domain name that resolves
  to a private or loopback address is not refused, since only DNS can say. `did_for` is
  unchanged. `docs/architecture/IDENTITY.md` now states the contract for the fetch the
  caller performs: HTTPS only, no redirects, refusing private and loopback addresses after
  DNS resolution, caching for at most one hour, and treating a document that no longer
  lists a key as the answer, so a passport a revoked key signed no longer verifies. (#696)

- **A disclosure can be checked the way an authority verifies it (Impl. Reg. (EU) 2026/2
  Art. 5(1), Annex III).** Two checks run before publishing, and both report, never refuse.
  `unsold_goods::derogations_missing_documents` takes a year's records and the kinds of
  document each holds, and lists the lines of the table, keyed as `aggregate` keys them,
  that cite a derogation while some record lacks a document Del. Reg. (EU) 2026/296 Art. 3
  lists; it reuses `DiscardRecord::missing_evidence`, is empty when nothing is missing, and
  leaves the record as it was. `DeliveryFigure` is what one delivery or reception document
  states, a number of units, a weight in grams, or both, each optional. It sits beside the
  document and not in the record, since one note can cover several discards and one discard
  can rest on several notes, and it has its own schema, `delivery-figure` v1.0.0
  (`DELIVERY_FIGURE_SCHEMA_KEY`, in `document_schemas()`), so a host can check the figure it
  takes in. The `discard-record` schema is unchanged. `compare_deliveries` takes the
  disclosed totals (`DisclosedTotals::from_lines`) and a year's documents, each with an
  identifier the caller chooses, and reports the units difference and the weight difference
  separately, each as a share of the disclosed figure and against the 10 % Annex III allows
  (strictly under it, as the act says "less than"), because the act does not say how weight
  is measured against it. Each document counts once however many records cite it; one given
  twice with different figures is named in `conflicting_documents`; a document that states no
  figure is counted in `without_figure` and never added as zero. Annex III's risk criteria, a
  high share of unknown treatment and numbers unusually low, set no threshold and are not
  rules. (#629)

- **An unsold-goods report is presented in the Annex I format.** Commission Implementing
  Regulation (EU) 2026/2 Art. 2(1) binds the presentation of a disclosure, as well as its
  content, to Annex I, and nothing here wrote that presentation, so each host restated its
  layout and formatting rules. `dpp_domain::unsold_goods::annex_i_table` turns an
  `UnsoldGoodsReport` into an `AnnexITable`: the header block, the twelve columns with
  the "Waste treatment operations" and "Destruction" groups each sits under, one row per
  line, and the two narrative rows, with every cell already text. A host draws it as HTML,
  PDF or anything else and formats nothing; the table serialises as JSON. One function
  per rule writes a value, each citing its provision: `format_whole_number` (no
  separators, Section 2), `format_quantity` (`±` on an estimate, notes (f) and (g)),
  `format_date` (dd/mm/yyyy), `format_packaging` (Yes or No), `format_percentage`,
  `format_total_destruction` (the sum note (i) defines, computed and never stored),
  `format_cn_codes` and `format_reason`. A reason cell is the point of Delegated
  Regulation (EU) 2026/296 Art. 2 the line cites, then its own detail, or the detail alone
  where no point is cited. The act's English wording is in the one file
  `unsold_goods/annex_i/headings.rs`. A report whose treatment split does not total 100 is
  presented as disclosed; `lint_unsold_goods_report` reports it. (#628)

- **`OperatorRole` names a producer responsibility organisation and a waste management
  operator.** `OperatorRole::ProducerResponsibilityOrganisation` and
  `OperatorRole::WasteManagementOperator` are the two receivers of a waste battery's
  responsibility under Regulation (EU) 2023/1542, Art. 77(7), second subparagraph, besides
  the producer. They serialise as `producerResponsibilityOrganisation` and
  `wasteManagementOperator`, and are in `OperatorRole::ALL`. Neither can be the Art. 4(2)
  operator. A waste handover can now record its receiver's role, where before it had to
  name a role that is not true of the receiver. A reader built before this release refuses
  either value. (#729)

- **`BatteryData::content_facts` returns the facts the publish gate reads for a battery.** It takes
  the placing date the caller holds (`None` when it holds none, and the battery's own
  `placedOnMarketDate` is then used) and returns the `BatteryFacts` the gate builds, so a caller
  that checks a battery before it is a `Passport` reads the same second-life limb and placing
  date. A battery whose `batteryStatus` is repurposed, re-used or remanufactured takes the
  second-life limb; no other status does. Two placing dates that differ are refused with the
  gate's own error. The gate builds its facts through this method. (#611)

- **`UnverifiedEnvelope::kid` is offered for a `vc+cose` envelope.** It is the `kid` (label 4)
  of the protected header of the envelope's `COSE_Sign1`, as UTF-8 text: a hint for choosing a
  key, and not verified, as for a `vc+jwt` or `vc+sd-jwt`. A `kid` in the unprotected header
  is not offered, because `verify_sign1` never reports one. The message is read by the rules
  of `verify_sign1` that need no key, so one that verifier would refuse for its structure or
  for a header rule that needs no key, such as `crit` or a missing protected `alg`, gives
  `None`, as does one whose `kid` is not UTF-8. One whose `alg` is not the key's still gives
  its `kid`, since that takes the key to judge. The new
  `dpp_crypto::cose::unverified_protected_kid` reads that `kid` without verifying anything.
  (#694)

- **JAdES B-T, B-LT and B-LTA construction.** `PreparedJades::assemble_with_timestamp` adds
  an RFC 3161 signature time-stamp as an ETSI `sigTst` through the `TimestampAuthority` port,
  and the result is a flattened JWS JSON Serialization. `JadesLongTermEvidence` adds typed,
  caller-supplied certificate and revocation material as `xVals`, `rVals` and `tstVD`
  components to a B-T signature. `ArchiveTimestampAuthority` receives the archive-imprint
  bytes ETSI TS 119 182-1 clause 5.3.6.2.3 defines: the base64url payload, protected-header
  and signature segments, each followed by a period, then the `etsiU` components in order
  with no separator between them. Base64url components are appended as their encoded strings,
  unchanged; clear-JSON components are each canonicalized with RFC 8785, which is not a
  canonicalization of the whole input; DSS 6.2 does not canonicalize and no independent
  validator is known to judge a clear-JSON archive time-stamp, so Base64url is the default and
  the one the oracle checks. The clear-JSON input is recomputed in tests with a second
  RFC 8785 implementation (`serde_json_canonicalizer`, a dev-dependency), which also agrees
  with the crate's canonicalizer over arbitrary JSON. The authority must hash the supplied bytes unchanged.
  Archive tokens are appended as `arcTst`, and renewal preserves prior components while
  adding `anyValData` when new validation data is needed. Every step that reaches a
  time-stamping authority borrows the signature it extends, so a failed request loses
  nothing, and a returned token that is not a `ContentInfo` of type `id-signedData` (the whole
  `TimeStampResp`, base64 text, a buffer cut off before its `SignedData`) is refused as
  `NotATimeStampToken`. The validation values an archive step takes go in by value; a caller
  that retries a failed step keeps a copy.
  The DSS 6.2 oracle recognizes generated signatures at `JAdES-BASELINE-T`,
  `JAdES-BASELINE-LT` and `JAdES-BASELINE-LTA` and detects a corrupted imprint; local
  self-signed test certificates establish structure and level only, not trust or qualified
  status. The ports do no I/O, and the caller remains responsible for evidence selection and
  validation. (#687, #712)

- **A JAdES signature restored at each stage.** The stage a signature has reached lives in
  memory, and B-LT evidence and archive time-stamps are added days after signing, so a
  restart ended the lifecycle. `JadesSignature::restore` reads a serialized B-T, B-LT or
  B-LTA back, with its components preserved as written, and `restore_archived` does so for
  B-LTA alone. Restoration is structural: it does not verify the signature or the
  time-stamp tokens. It refuses a protected header that is not a baseline signature's (no
  `alg` naming a digital signature, none of the digest references `x5t#S256`, `sigX5ts` and
  `x5t#o` that Table 1 asks for, no claimed signing time, or an `iat` or `sigT` in the wrong
  form; a `sigT` may be `Z` or `+00:00`); a protected header with
  `x5t`, which clause 5.1.6 forbids, with `adoTst`, whose validation data cannot be placed
  where clause 5.3.6.1 puts it, or with `sigD`, `crit` or `b64` other than `true`, whose
  archive-imprint input is not built; the reference components Table 1 forbids at B-LT and
  B-LTA (`xRefs`, `axRefs`, `rRefs`, `arRefs`, `sigRTst`, `rfsTst`); a second `xVals`,
  `rVals`, `axVals` or `arVals`; an evidence component (`xVals`, `rVals`, `axVals`, `arVals`,
  `anyValData`, `tstVD`) whose value is not the shape Annex B gives it, such as
  `{"xVals": null}`; a `tstVD` that does not immediately follow its `sigTst` or `arcTst`
  (clause 5.3.6.1); a `sigTst` or `arcTst` that is not a well-formed RFC 3161 container; a
  `canonAlg` that contradicts the incorporation; and mixed incorporation. Assembling a B-T
  signature refuses a header that names the signing certificate only through `x5c`
  (`NoCertificateDigest`), which Table 1 does not accept as a reference at any level. (#712)

- **JWS verification returns authenticated payload bytes.** `verify_jws_with_payload`
  verifies a compact JWS or a flattened JWS JSON Serialization and returns the decoded
  payload only after the signature verifies. It refuses general serialization, ignores
  unknown top-level members, and refuses an unprotected `header` that repeats a protected
  parameter or carries `crit` or `b64`. `verify_jws` stays compact-only and refuses the JSON
  form with `JwsError::JsonSerialization`: it returns a verdict and not the bytes it covers, and a caller that
  then splits the same string on `.` would read a payload out of text, such as the
  unprotected `header`, that the signature does not cover. Both report each refusal as a
  `JwsError`, with malformed payload base64url as `JwsError::BadPayload`. `dpp-vc` reads the claims of a
  token, the signed document of a snapshot and the payload of an identity signature from
  the returned bytes, and maps authenticated malformed payloads to
  `JoseError::MalformedPayload` for VC JWTs and `BadClaim("payload")` for status-list
  tokens, and reports protected `b64: false` as `UnencodedPayload`. `HeaderRefusal` gains
  `UnsupportedParameter` (the enum is `#[non_exhaustive]`). (#713)

- **JAdES protected headers refuse blank values and non-signature algorithms.**
  `JadesHeader::to_json_bytes` rejects whitespace-only `alg` values and blank supplied `cty`
  values with distinct errors, and refuses an `alg` that is not a registered JOSE digital
  signature algorithm (`none`, `HS256`, `RSA-OAEP` and the like) as
  `NotADigitalSignatureAlgorithm`: a JAdES signature is a digital signature a signing
  certificate backs (clauses 5.1.2 and 5.1.7), and neither an unsecured JWS, a MAC nor an
  encryption algorithm is one. (#711)

- **Configurable clock-skew leeway for JWT, COSE, and SD-JWT temporal verification.**
  `VerifyOptions::with_leeway(seconds)` defaults to zero, is capped at five minutes, and
  applies equally to `exp` and `nbf`. (#693)

- **`TransferChain::from_value`: a stored chain read with its refusal as a value.** It applies
  the check `Deserialize` applies, and returns `ChainReadError`. `Refused` holds
  `TransferError::InvalidChain`, which names the passport and the record that breaks the
  chain's invariant, and `Malformed` holds the `serde_json::Error` for a value that is not the
  shape of a chain. A host tells the two apart by the variant, where it had to recognise the
  wording of a `serde` error. `Deserialize` is unchanged, so every existing reader still
  refuses an invalid chain. The argument is borrowed, so a chain embedded in a larger
  document is read in place. (#630)
- **`dpp_crypto::keystore::KeyBackend`: where signing keys live.** A trait of `load_key`,
  `public_key`, `archived_public_keys`, `list`, `generate_key_with` and `rotate`, with
  `generate_key`, `rotate_key`, `rotate_key_to`, `revoke_and_rotate` and `has_key` provided.
  `KeyStore` implements it, and so does an `Arc` of any backend. `load_key` returns a
  `KeyEntry`, which is one key for as long as it lives, so a caller that takes the `kid` from
  it and then signs cannot be handed a different key by a rotation in between. There is no
  `sign(key_id, message)`, which would bring that race back. Rotation is on the trait because
  archiving the old key and installing the new one is one write in the backend, and a
  compromise has to revoke every copy of the key in that write. `KeySigner` is the private
  half of a key that is not held in memory; `KeyEntry::from_signer` makes an entry over one,
  and `PublicKeyInfo::new` makes the public view, so a backend outside this crate can
  implement the trait. `MemoryKeyStore`, behind the `test-utils` feature, is a second
  backend, and the signing, rotation and DID-document tests run against it as well as the
  file store. No hardware or remote backend ships. (#646)

- **An issued SD-JWT VC can expire.** `sd_jwt_vc::issue` writes `exp` and `nbf` when they
  are given, at the root, where neither is ever concealed (RFC 9901 clause 9.7): a Holder
  cannot leave either out of a presentation or change it without breaking the
  signature, and `verify` refuses the credential from its `exp` on. Tested on what this
  crate issues. A credential may have no `exp` only beside a `status` reference, as
  OpenID4VC HAIP 1.0 clause 6.1 has it for an Issuer that limits validity, so it is
  withdrawn by the list, or by its `exp`, or by both. (#659)

- **`dpp_vc::token_status_list`: a status mechanism for issued SD-JWT VCs.** The IETF
  Token Status List of draft-ietf-oauth-status-list-21: `TokenStatusList`, the list of
  1, 2, 4 or 8 bits per entry, which reads and writes the `lst` text (zlib, then
  unpadded base64url) and refuses a list that expands past a budget;
  `StatusReference`, the `status` claim an issued credential carries, which
  `sd_jwt_vc::issue` writes when `Issuance::status` names one; and `StatusListToken`,
  the check a verifier makes. `StatusListToken::verify` takes the signed
  `statuslist+jwt`, a key and the time, and `status` answers `Status::Valid`,
  `Revoked` or `Suspended` for a reference, after the token's `sub` has been matched
  to the reference's `uri`. A list that is expired, signed by another key, for another
  URI, or too short for the index, answers nothing. Fetching, caching and publishing a
  list need a host and are not here, and neither is the CBOR form. The draft is not an
  RFC and no conformance is claimed; the standards register says so. It is tested on
  the draft's own examples and its Appendix C lists, and against an independent
  implementation, `@owf/token-status-list`, which reads the tokens this crate accepts,
  refuses the ones it refuses, and issues tokens this crate reads
  (`status-list-oracle.yml`). The list decoder and the reference reader are fuzzed
  (`token_status_list_decode`). (#654)

- **`dpp_crypto::cose`: `COSE_Sign1` signing and verification** under EdDSA, ES256,
  ES384 and ES512, beside `jws`. `sign_sign1` writes a tagged message and
  `verify_sign1` returns the payload and the protected `kid`, `typ` and content type.
  `dpp-crypto` gains a CBOR dependency, `cbor4ii`, with its default features off; it
  has no dependencies of its own. (#639)

- **`jws::PublicKey`, a validated public key and its algorithm.** It is built with
  `from_bytes` or `from_jwk`, and reads back as `algorithm`, `as_bytes`, `jwk`,
  `thumbprint`, `thumbprint_uri` and `published_jwk`. `verify` checks a signature
  under it. (#586)

- **`jws::PublicKeyError`**, why bytes were refused as a public key. (#586)

- **`jws::KeyAlgorithm` is re-exported at the `jws` root**, as
  `dpp_crypto::jws::KeyAlgorithm`. It was reachable at `jws::algorithm::KeyAlgorithm`
  and still is. (#586)

- **`keystore::PublicKeyInfo::public_key()`** returns the recorded key as a
  `PublicKey`, validated as a key of its recorded algorithm. (#586)

- **`keystore::KeyEntry::public_key()` and `sign()`**, the public half of a key pair
  and a signature under it. (#586)

- **ES256: ECDSA over P-256 with SHA-256, alongside Ed25519.** `KeyAlgorithm::EcdsaP256`
  is written and read as `"ES256"`, in JWS headers and in the key store. Signing uses
  RFC 6979 deterministic nonces and writes low-S signatures. Verification takes the
  64-byte `R ‖ S` form and accepts high-S, the form the RFC 7515 Appendix A.3 example
  uses. ECDSA is malleable, so nothing may key on signature bytes. A P-256 key is held
  in SEC1 uncompressed form. An EC JWK is read only with `crv: P-256`, full-length `x`
  and `y`, and a point on the curve (RFC 7518 §6.2.1); its thumbprint follows RFC 7638
  §3.2. `verify_jws` names the algorithm in its wrong-length error, so a P-256 key
  reports `ES256 signature must be 64 bytes`. A key store holding a P-256, P-384 or
  P-521 key fails closed in a build from before this change, so once one exists the
  crate cannot be rolled back. An older build must not be run against the same file,
  even briefly: its saves replace the file from its own map, which has no such key.
  (#587, #588)

- **`KeyStore::generate_key_with(key_id, algorithm)` and `KeyStore::rotate_key_to(key_id,
  algorithm)`** create a key of either algorithm. `rotate_key` keeps the key's algorithm,
  and archived keys keep theirs. (#587)

- **`jws::ES256_ALG` and `jws::P256_CRV`**, the JOSE identifier and the JWK curve name,
  re-exported beside their Ed25519 counterparts. (#587)

- **`jws::SignatureLengthError`**, the typed error a signature of the wrong length
  returns through `anyhow`, so a caller can `downcast_ref` it and tell it from a bad
  signature. Its text is unchanged for Ed25519 and ES256: `Ed25519 signature must be 64
  bytes` and `ES256 signature must be 64 bytes`. For ES384 and ES512 it reads `ES384
  signature must be 96 bytes` and `ES512 signature must be 132 bytes`. (#587, #588)

- **ES384 and ES512: ECDSA over P-384 with SHA-384 and over P-521 with SHA-512.**
  `KeyAlgorithm::EcdsaP384` and `KeyAlgorithm::EcdsaP521` are written and read as
  `"ES384"` and `"ES512"`, with the rules of ES256: RFC 6979 deterministic nonces,
  low-S signatures written, high-S accepted on verification, and `R ‖ S` of 96 and 132
  octets (RFC 7518 §3.4). An EC JWK is read with `crv: P-384` or `P-521` and
  full-length coordinates on the curve (RFC 7518 §6.2.1), and the curve decides the
  algorithm. A key on either curve is held in SEC1 uncompressed form. A Holder key in a
  Key Binding `cnf` may be on either curve. `PublicKeyError` gains `P384` and `P521`,
  which is not a break: the enum is `non_exhaustive`. (#588)

- **`jws::ES384_ALG`, `jws::ES512_ALG`, `jws::P384_CRV` and `jws::P521_CRV`**, the JOSE
  identifiers and the JWK curve names, re-exported beside the ES256 constants. (#588)

- **`keystore::KeyEntry::from_private_jwk` builds a signing key from a private JWK, in
  memory.** It takes the `secretKeyJwk` of a key someone else generated, such as a key
  file of the W3C VC-JOSE-COSE test suite. The `kty` and `crv` pair decides the
  algorithm (`OKP` with `Ed25519`, or `EC` with `P-256`, `P-384` or `P-521`), and a
  declared `alg` must name it. The public members must be the key that `d` derives
  (RFC 7518 §6.2.2, RFC 8037 §2). Each refusal has its own `keystore::PrivateJwkError`
  variant: no `d`, an unsupported key, an `alg` naming another key, public members that
  are not a point on the curve, a `d` of the wrong length or not a valid scalar, and a
  `d` that does not match the public key. The key is never written to a `KeyStore`,
  which holds only keys it generated. (#589)

- **EC issuer keys in `dpp-vc`, issued and verified end to end.** A `did:web` document,
  the VC-JWT envelope and the SD-JWT VC issuer metadata publish and resolve P-256,
  P-384 and P-521 keys in their own JWK shapes, under the `kid` a token names. The
  caller selects the issuer key in each format. For a VC-JWT, `authenticate_access_credential`
  resolves the envelope's `kid` in the DID document the caller passes in. For an SD-JWT
  VC, `build_issuer_metadata` publishes the keys, the caller picks the one whose `kid`
  matches the token's and reads it with `PublicKey::from_jwk`, and `verify` checks the
  token against that key without a lookup of its own. A rotation from Ed25519 to an EC
  key keeps the signature of every credential and passport issued before it verifiable,
  for as long as the archived key stays published and not revoked. A token whose `kid`
  names the other key of its document is refused. The SD-JWT VC Key Binding tests cover
  every issuer and Holder algorithm pair, and a presentation for another audience is
  refused for each pair. The README section "Issuer keys: Ed25519 and the EC curves"
  shows the published shapes. (#590)

- **`dpp_vc::jose`: sign and verify any W3C credential or presentation as VC-JOSE-COSE.**
  `sign_credential` and `sign_presentation` secure a credential as a `vc+jwt` and a
  presentation as a `vp+jwt` (W3C Securing Verifiable Credentials using JOSE and COSE,
  §3.1), under a `KeyEntry` the caller supplies, in EdDSA, ES256, ES384 or ES512.
  `verify_credential` and `verify_presentation` check the compact form, the header
  (no `crit`, and `alg` is the key's, so `alg: none` is refused), the signature, `typ`
  and `cty`, the payload, `vc` and `vp` claims, the time claims, and `iss` against the
  credential's `issuer` (§4.1.2). Every refusal is a variant of `jose::JoseError`. Three rules are the caller's to know:
  - Verifying a presentation and verifying its credentials are two operations (VC-JOSE-COSE
    §5.1 and §5). `verify_presentation` checks the presentation's own token and judges
    each envelope as an envelope (see Changed), and lists the envelopes in `VerifiedPresentation::envelopes()`
    unverified. `VerifiedPresentation::verify_credentials` verifies every credential under
    the key the caller gives for its envelope, and fails on the first that fails;
    `UnverifiedEnvelope::verify` verifies one. Only a `vc+jwt`, a `vc+sd-jwt` and a `vc+cose` can be verified. The
    payload from `VerifiedPresentation::payload()` still carries each envelope's raw
    `data:` URL, so a credential's verified claims are the ones `verify_credentials` or
    `UnverifiedEnvelope::verify` return.
  - Time and audience are explicit, in a `VerifyOptions`. Under a `now`, `exp` and `nbf` must
    be numbers and are held to `now` with no leeway; without one neither is read. `iat` is
    never checked when verifying. A token whose `aud` does not name the audience is refused.
  - Undeclared top-level members are refused at signing unless named in
    `extension_terms`. The base vocabulary is `jose::CREDENTIAL_TERMS` and
    `jose::PRESENTATION_TERMS`, the terms the VC Data Model 2.0 context defines, with the
    JWT registered claim names. `vc` and `vp` are refused even when declared.
    Signing also refuses an `iss` that is not the issuer, and an `exp` or `nbf` that is
    not a number, as verification does. A presentation's `holder`, when present, must be
    a URL or an object with a URL `id`, and a credential's subject object must carry a
    claim besides its `id`. An `iss` that is not a string is refused for a presentation as
    well. Verification ignores members it does not know.

  The W3C VC-JOSE-COSE test suite's verification inputs, and its issuance inputs signed
  with its own keys, are vendored under `crates/dpp-vc/src/jose/fixtures` and each
  verdict is a test. (#591)

- **`jws::signer::sign_typed_with(key, payload, kid, typ, cty)`** signs with a `KeyEntry`
  in hand, such as one from `KeyEntry::from_private_jwk`. `sign_typed` loads the key from
  the store and calls it, and the two return the same token for every algorithm. (#591)

- **`jws::verifier::header_refusal(jws, expected)` and `jws::HeaderRefusal`** say why a
  protected header may not be acted on: unreadable, carrying `crit`, or an `alg` that is
  not the key's. `verify_jws` is unchanged: it still answers `false` for each of them,
  and it still decides by the same function. (#591)

- **An independent JOSE library now judges the VC-JOSE-COSE tokens `dpp_vc::jose` signs,
  and signs some for it to verify.** `jose-oracle.yml` runs `jose` 6.2.17 (panva),
  pinned by a committed lockfile and installed with `npm ci --ignore-scripts`. It reads
  the W3C suite's issuance inputs, rows 1 to 5, and credentials and presentations
  under EdDSA, ES256, ES384 and ES512, all signed with the suite's keys. For each token it
  checks the signature under the JWK published for the `kid`, that `alg` is the key's own,
  `typ` and `cty` exactly as written, the `kid`, the payload, and each `vc+jwt` a
  presentation envelops; its negative controls must fail first. The suite's runner reads
  only what an implementation reports about itself, so this, and for P-521 the only
  independent check this repository has, is the evidence for the issuing side. In the
  other direction the library signs credentials and presentations, with high-S and low-S
  ECDSA signatures both on purpose, and `dpp_vc::jose` verifies them: this workspace
  signs low-S and verifies both, and the check fails if the file holds no high-S
  signature for an algorithm. The library knows no JSON-LD and no VC Data Model, so it
  judges the JOSE envelope and nothing else, and no conformance is claimed. (#593)

- **`dpp_vc::jose`: sign and verify a credential or presentation as an SD-JWT.**
  `sign_credential_sd_jwt` and `sign_presentation_sd_jwt` secure a credential as a
  `vc+sd-jwt` and a presentation as a `vp+sd-jwt` (VC-JOSE-COSE §3.2), concealing the claims
  the caller names as `dpp_crypto::sd_jwt::ClaimPath`s, and return the `SdJwt` with its
  Disclosures. `verify_credential_sd_jwt` and `verify_presentation_sd_jwt` verify the
  combined format `<JWT>~<Disclosure>~...~`. The header rules and the signature are those of
  the `vc+jwt` form, applied to the Issuer-signed JWT; the Disclosures are then applied
  (RFC 9901 clause 7.1), and every other check of the `vc+jwt` form is made on the processed
  payload, which is the JWT Claims Set of §5.2. Every refusal is a `JoseError` variant:
  `MalformedSdJwt`, `InvalidDisclosures`, `KeyBindingMissing`, `KeyBindingRefused`,
  `UnconcealableClaim`, `DisclosurePathNotFound` and `ReservedSdJwtMember`. Rules to know:
  - A signer refuses a path that starts at `@context`, `type`, `credentialStatus`,
    `credentialSchema` or `relatedResource` (§3.2.1: "SHOULD be disclosed"), or at `iss`,
    `aud`, `exp`, `nbf` or `cnf` (RFC 9901 clause 9.7), and a path that selects nothing. A
    verifier checks a claim that arrived in a Disclosure as one in the clear.
  - A claim that was concealed and not disclosed is absent to the checks, so a required one
    is refused. `type` concealed and disclosed, as the suite's own presentation has it, is
    read as if it had been in the clear.
  - Whether Key Binding is required is the caller's decision, with no default (RFC 9901
    clause 7.3 and §9.5): a `KeyBindingRequirement` is passed to every SD-JWT verifier.
  - `UnverifiedEnvelope::verify` and `VerifiedPresentation::verify_credentials` now verify a
    `vc+sd-jwt` envelope.

  The W3C test suite's rows 17 to 26 are vendored with their pins, and each verdict is a
  test. The independent SD-JWT oracle, with both of its libraries, judges the tokens this
  crate issues as `vc+sd-jwt` and `vp+sd-jwt`, among them the issuances of rows 17 to 19.
  No conformance is claimed. (#632)

- **`dpp_vc::jose`: credentials and presentations secured with COSE, as `vc+cose` and
  `vp+cose`** (VC-JOSE-COSE §3.3). `sign_credential_cose` and `sign_presentation_cose` take
  what the `vc+jwt` signers take and return a tagged `COSE_Sign1`; `verify_credential_cose`
  and `verify_presentation_cose` take its bytes, the key and the `VerifyOptions`. Rules to know:
  - The payload is the document as UTF-8 JSON (§3.3.1: "The unsecured verifiable credential
    is the unencoded COSE_Sign1 payload"), in RFC 8785 canonical form when signed, and is not
    a claims set. A member named `exp`, `iss` or `aud` is an undeclared term at signing, and
    `vc` and `vp` are refused at signing only as undeclared terms: VC-JOSE-COSE §1.1.2.1 is
    stated for a JWT Claims Set. A verifier refuses neither.
  - An integer beyond ±(2^53 − 1) is refused at signing (`JoseError::Signing`), as the
    `vc+jwt` signer refuses it: RFC 8785 writes every number as an IEEE 754 double, so it
    would be signed as another number.
  - The signers write protected `alg`, `kid` (the UTF-8 bytes of the identifier given), `typ`
    `application/vc+cose` or `application/vp+cose`, and content type `application/vc` or
    `application/vp`, and no CWT claim. The verifier holds `typ` and the content type to the
    policy the `vc+jwt` form applies to `typ` and `cty`, though §3.3.1 says SHOULD for both.
  - `UnverifiedEnvelope::verify` and `VerifiedPresentation::verify_credentials` verify a
    `vc+cose` envelope, `data:application/vc+cose;base64,<base64>`, under the issuer's key. Where
    Key Binding is required a `vc+cose` envelope is refused, as a `vc+jwt` envelope is.
  - New `JoseError` variants: `Cose`, which carries the `CoseError`, and
    `UnreadableEnvelopeData`.

  The W3C test suite's rows 27 to 35 are vendored with their pins and each verdict is a test,
  and the suite now runs all 35 rows with none skipped. An independent COSE implementation,
  `go-cose` in Go, judges the messages this crate signs and signs the ones it verifies, in
  `cose-oracle.yml`. No conformance is claimed. (#633)

- **`dpp_crypto::cose` reads the CWT Claims header parameter** (label 15, RFC 9597) from the
  protected header, and `VerifiedSign1::cwt_claims` carries `iss`, `sub`, `aud`, `exp`, `nbf`
  and `iat` as `CwtClaims` (RFC 8392 §4). The parameter is refused in the unprotected header
  (`CoseError::CwtClaimsNotProtected`), since RFC 9597 §1 says a recipient "MUST NOT use the
  information in the CWT Claims header parameter beyond the integrity protection or
  authentication afforded". A repeated claim key, a claim of the wrong type, a tagged value
  and a time that is not finite are refused, and other claims are ignored. `dpp_vc::jose`
  applies `iss`, `exp`, `nbf` and `aud` as it applies the same JWT claims. (#633)

- **`ErasureReceipt` is serialisable.** It derives `Serialize` and `Deserialize`,
  with camelCase keys (`record`, `passportId`, `field`, `erasedAt`). A holder of
  erasable records answers an erasure with this receipt, and until now each one that
  put it on a wire had to declare its own copy of it. (#672)

- **`PassportScope` is serialisable behind `bundle`, and lists its outcomes.** The
  Art. 77(1) answer serialises as `required`, `notCovered`, `belowThreshold`,
  `capacityUnknown` or `notYetBinding`, and reads back. `PassportScope::ALL` lists
  the five, for a caller that has to account for each one: the enum is
  `#[non_exhaustive]`, so a match from another crate cannot be exhaustive. (#672)

- **`FieldError` is serialisable.** It derives `Serialize` and `Deserialize` as
  `{"field", "message"}`, the two members it already had. A caller that reports a
  validation failure to the person who sent the input no longer has to declare a
  copy of it to do so. (#672)

- **`CarrierLevel` is the level a `CarrierQualifier` claims, without its value.**
  `CarrierQualifier::level()` answers `Model`, `Batch` or `Serial`, and
  `CarrierLevel::as_str()` spells it `model`, `batch` or `serial`, stable enough for
  a metric label. A caller that only needs the level no longer has to re-declare the
  three names, nor match a `#[non_exhaustive]` enum with a wildcard. (#672)

- **`PersonalDataPort::summaries_for` lists what is held for a passport without its data.** It
  returns a `HeldSummary` for each record, present or erased, in the order stored: a present
  record's identifier, passport, field and storage time, or an erased record's
  `ErasureReceipt`. It is provided, so existing holders keep compiling. (#682)

### Changed

- **Concealing pads with decoy digests, so the length of `_sd` does not give the number of
  claims withheld.** `conceal` adds decoy digests (RFC 9901 clause 4.2.5) to the `_sd` array
  of an object that hides something, and `conceal_elements` adds decoy placeholders to an
  array that hides an element, until the number is a multiple of eight. Two passports that
  withhold two claims and six carry `_sd` arrays of one length. A decoy has no Disclosure,
  which a verifier ignores (clause 7.1), and a position chosen with `digests_for_paths` does
  not count it. The disclosures returned are the real ones only. In an `_sd` array the decoys
  sit among the real digests, which stay sorted by value, and in an array they go at random
  positions. The number is hidden to within eight, and whether an object conceals anything at
  all stays visible, which section 10.4 of the RFC also names as a side channel. A caller that read an `_sd` array's length as the number of claims hidden
  counts the disclosures instead. (#653)
- **An SD-JWT VC pads each object to the most its schema lets it hold, so a passport that lacks
  an optional restricted member carries as many digests as one that has it.**
  `ProductGroupAccessPolicy::concealable_members(path, scope)` returns how many members the
  object at a path can hold above `Public`, counted from the keys the policy holds and at the
  position each is written for. `dpp_crypto::sd_jwt::conceal_to(object, conceal_if, at_least)`
  pads `_sd` to the larger of that count and the number hidden, with no bucket, and an object
  that could hide a member and hides none still gets an `_sd` array, of decoys alone, which
  RFC 9901 section 10.4 asks for where a claim may be absent. `sd_jwt_vc::issue` asks the
  policy for each object it conceals in, and writes `_sd_alg` once, at the root of the JWT,
  when any object carries an `_sd`. `conceal` is `conceal_to` with a count of zero, so a caller that states none keeps the bucket
  of eight, as does `jose::disclose`. The count at the root of `productGroupData` is an upper
  bound: the schema walk records a shared definition's properties as bare names too, so some
  are counted that no passport can hold there, which costs decoys and hides nothing less. What
  stays visible is whether an optional object is present at all, and a count below the number
  hidden adds no decoys. A credential grows by the decoys of the members its passport lacks,
  about 61 bytes each. (#675)
- **`dpp_crypto::cose` reads RFC 9864's fully specified `alg` values.** `verify_sign1`
  accepts `-9` (ESP256), `-51` (ESP384), `-52` (ESP512) and `-19` (Ed25519) beside the
  polymorphic `-7`, `-35`, `-36` and `-8`, each for its own key's algorithm only: `-9` on a
  P-384 key, or `-19` on a P-256 one, is still `AlgorithmMismatch`. A COSE message from an
  issuer that follows the RFC, which deprecates the polymorphic values, is no longer
  refused. What is written does not change: `sign_sign1` still writes `-7`, `-35`, `-36` and
  `-8`, which the W3C VC-JOSE-COSE test suite's inputs carry. `accepts_cose_alg` is new, and
  `cose::algorithm` gains `ESP256_ALG`, `ESP384_ALG`, `ESP512_ALG` and `ED25519_ALG`. This
  is the COSE side of the choice #370 made for JOSE. (#657)

- **The minimum supported Rust version is 1.100, from 1.99.** The toolchain this
  repository builds and tests with moves to 1.100.0, the latest stable release,
  and `rust-version` follows it, so CI still enforces the floor every crate's
  README states. The W3C `vc-jose-cose` harness is a binary of the unpublished
  `dpp-tests` crate, so it builds with the same toolchain as the workspace. (#667)

- **dpp-registry no longer enables uuid's `v4` feature.** It never generated a version 4
  UUID, so a dependent that called `Uuid::new_v4` while relying on dpp-registry to switch the
  feature on must enable it itself. The crate now takes uuid from the workspace, which has
  `v7` and `serde`; the `js` feature it also named still arrives through `dpp-domain`. (#723)

- **A verifier no longer holds the `kid` to an absolute URL when there is no `iss`.**
  VC-JOSE-COSE §4.2 opens "When using controlled identifier documents with this
  specification", and §5 assumes key discovery "has succeeded prior to beginning the
  verification process": every verifier here is given its key, so it has no document to hold
  the `kid` against. `verify_credential`, `verify_presentation`, the SD-JWT verifiers and the
  COSE verifiers accept a bare thumbprint `kid` where they refused it, which the W3C suite's
  COSE rows 29 and 31 need. A credential's `iss`, when present, must still be its issuer
  (§4.1.2); a presentation's is not compared with its holder. The signers still refuse such a `kid` (`KidNotAbsolute`), in all three forms, so the tokens this crate
  writes stay strict. This relaxes a refusal and breaks no caller that did not depend on it.
  (#633)

- **A presentation's verifier judges its envelopes as envelopes, and no more.**
  `verify_presentation`, `verify_presentation_sd_jwt` and `verify_presentation_cose` check an
  envelope's `type`, its `@context` and that its `id` is a `data:` URL, and no longer refuse a
  `vc+jwt` envelope whose data is not a compact JWS or a `vc+sd-jwt` envelope whose data is not
  an SD-JWT. VC-JOSE-COSE §5.1 makes verifying a presentation and verifying its credentials two
  operations, so what is inside an envelope is read when the credential is verified, by
  `UnverifiedEnvelope::verify` and `VerifiedPresentation::verify_credentials`, which refuse
  content that cannot be read, wrapped in `JoseError::CredentialRefused`, with the variant that
  says why. Of what is inside, the presentation's verifier reads only the protected header's
  `kid` of a `vc+jwt` or `vc+sd-jwt` envelope, as a hint that is not verified and is absent when
  the data cannot be read. The W3C suite's row 31 envelops a `vc+jwt` whose data is no compact
  JWS and expects the presentation to verify. (#633)

- **The base64 of a `data:` URL is read with the WHATWG Infra Standard's "forgiving-base64
  decode"**, which removes ASCII whitespace, drops up to two trailing `=` from a text whose
  length is a multiple of four, and refuses a length of one modulo four and any character
  outside the standard alphabet. It is more forgiving than RFC 2045, which pads. The W3C
  suite's own presentation (row 7) envelops a `vc+cose` whose base64 has no padding and ends in
  a line feed, and expects success. A `vc+jwt` or `vc+sd-jwt` envelope in `;base64` form is
  read the same way. (#633)

- **The dependencies of the published crates moved, and some were removed.** `serde_jcs`, the
  RFC 8785 canonicalisation under `jws::canonicalize`, moves from 0.2 to 0.4, and
  `jsonschema`, which no public item names, from 0.61 to 0.63. `dpp-crypto` no longer
  depends on `flate2` or `async-trait`, `dpp-domain` on `serde_with`, and `dpp-registry` on
  `thiserror`. (#663)

- The workspace requires at least `serde_json` 1.0.157, where it required 1.0.145. That
  release fixes two RustSec advisories against `serde_json`: RUSTSEC-2026-0649, "Deserializing
  RawValue from Map skips JSON validation", and RUSTSEC-2026-0650, "Parsing Value from untrusted
  input can overflow stack". A consumer of the published crates now resolves `serde_json`
  1.0.157 or later. The minimum is a lowest version, not an exact pin, so a consumer still
  resolves the newest compatible release. (#740)

### Fixed

- **The key store file is written readable by its owner alone on Unix.** Each save wrote a
  temp file with the process's default mode, often `0644`, and renamed it over the store,
  so other local users could copy the encrypted records and try passphrases against them
  offline. The temp file is now made new with mode `0600`, after removing one a crashed
  save left, and is never opened through a symlink. A store written before keeps its mode
  until its next save. (#719)

- **A key store save that returns survives a crash, on Unix.** Each save synced the temp
  file and renamed it over the store, but never synced the directory the rename changed,
  so after a power loss the store could come back as it was before the save, without a
  key the save had added. The directory is now synced after the rename, and after
  `KeyStore::create` links a new store into place. A save whose sync fails returns that
  error, and the handle still holds what the file now holds, so its entries follow the file
  and the next save keeps the change. (#719, #720)

- **`SdJwt::disclosed_payload_with_key_binding` refuses a Key Binding JWT whose header sets
  `b64` to `false`,** as `SdJwtError::KeyBindingRejected("b64")`, before its signature is
  checked. A Key Binding JWT is a JWT, and RFC 7797 §7 forbids a JWT to use `b64` with a
  `false` value; the `dpp_vc::jose` verifiers already refused one in a `vc+jwt`. A `b64`
  of `true`, which names the ordinary encoding, is still read. (#637)

- **The DID document no longer lists a revoked current key.** `build_did_document` read
  `revoked` only on archived keys, so a store whose current key was revoked published it as
  the first verification method and in `authentication`, vouching for a key the SD-JWT VC
  issuer metadata already left out. The current key is now listed only when it is not
  revoked, so the two documents publish the same keys. With no current key there is no
  `authentication`, since DID Core 1.0 §5.3.1 allows no empty one, and with no key at all
  there is no `verificationMethod` or `assertionMethod` either. A store reaches this state
  only from its file: one written before key stores carried an integrity tag, opened with
  `KeyStore::open_and_migrate`. The W3C DID suite now runs over both documents. (#623)

- **A rotation never makes a revoked key valid again.** `KeyStore::rotate_key` archived the
  current key as not revoked whatever its flag, so a hygiene rotation of a revoked current
  key put it back in the DID document and the issuer metadata, and its signatures verified
  again. A revoked key is now archived revoked. (#623)

- **A token signed while its key rotates names the key that signed it.**
  `LocalIdentityService::sign_passport`, `sign_access_credential` and
  `sd_jwt_vc::issue` read the key store twice: once for the thumbprint in the `kid`,
  and once to load the key that signs. A rotation between the two reads gave the
  token the replaced key's `kid` and the new key's signature, which no verifier
  accepts, so a passport signed in that moment stayed unverifiable. Each now loads the
  key once and takes both from it, signing with
  `jws::sign_typed_with`. With four threads signing while another rotates the key,
  every token now verifies against the keys published once the rotations stop; with
  the two reads, each of the three signers produced such a token in each of three
  runs. Migration: none. (#622)

- **A JAdES header never carries a thumbprint that contradicts its chain.** For a
  `CertificateRef::ChainWithThumbprint`, `JadesHeader::to_json_bytes` and `prepare` now
  compare `x5t#S256` with the SHA-256 digest of `chain[0]`, and refuse the header with the
  new `JadesError::ThumbprintMismatch` when they differ or when `chain[0]` is not base64.
  Before, both were written, so the header referenced one certificate and carried another.
  `is_eu_recognised_profile` still answers only whether the format is present. Migration:
  none for a reference built by `chain_of_der`, which takes the digest from the chain; a
  reference built by hand must carry the digest of its first certificate. (#700)

## [0.24.0] - 2026-11-16

### Breaking

- **`ObligationEvent` gains a `bundle` field.** It names the signed bundle an
  event came from, as a `BundleOrigin` (bundle version and content hash), and is
  `None` for every date the build holds itself. `None` is left out of the JSON,
  so every event a calendar returns today serialises as it did. Code that builds
  an `ObligationEvent` with a struct literal adds `bundle: None`. (#508, #565)

- **Unsold goods is no longer a product group.** ESPR Art. 24 reaches discarded
  unsold consumer products generally, and only the Art. 25 destruction ban is
  limited to the products of Annex VII, so the duty is an operator's, over a
  financial year, layered over every product group. Holding it in a product-group
  slot made a sibling of it: it had a variant of its own, a catalog manifest, a
  plugin borrowed from textile and a signed passport carrying a disclosure that
  no act asks anyone to carry in one. It is now `dpp_domain::unsold_goods`, a
  module of its own.
  - **Removed:** `ProductGroup::UnsoldGoods` and `ProductGroupData::UnsoldGoods`
    (and `UnsoldGoodsReport`'s `ProductGroupPayload` impl); the `unsold-goods`
    catalog manifest, so the catalog holds eleven groups; the `unsold-goods`
    entry in `VersionedSchemaRegistry::new()`; the check in `Passport::validate`
    that such a passport has a line; the `unsold-goods` AAS submodel template and
    its place in the product-group dispatch; the textile plugin's unsold-goods
    path, which gave the plugin a second product group it could not name; and the
    `unsoldGoods` row of the calculator registry. The instruments
    `unsold-goods-format-2026-2` and `unsold-goods-derogations-2026-296` stay, and
    so does the framework's record of Arts. 24 and 25, but none is bound to a
    product group any longer: their bindings are gone, their substance is in
    their notes, and `determinable_for("unsold-goods")` answers nothing, as it
    does for any key that is not a group.
  - **Moved, unchanged:** `UnsoldGoodsReport`, `DisclosingEntity`,
    `DisclosureScope`, `FinancialYear`, `LegalEntityIdentifier`,
    `DiscardedProductLine`, `DiscardedQuantity`, `DiscardReason` and
    `WasteTreatmentSplit` from `dpp_domain::product_group` to
    `dpp_domain::unsold_goods`. The crate-root re-exports are where they were.
    `CnCategory` and `CnCategoryError`, which the old module re-exported, can no
    longer be imported from `dpp_domain::product_group` or
    `dpp_domain::product_group::data`; they stay at the crate root, in
    `dpp_domain::identifier` and in `dpp_domain::unsold_goods`.
  - **The schema is a family of its own, with its version numbers kept.**
    `unsold-goods` v2.0.0 moved byte for byte from `schemas/unsold-goods/` to
    `document-schemas/unsold-goods/`, and is validated through
    `unsold_goods::document_schemas()`, a registry that holds only this module's
    schemas, the discard record's among them (see Added). The shape is the same,
    the `$id` is the one already published, and a published
    schema version is never modified, so it was neither renumbered nor republished
    as a first version. A product-group registry listing it would also have had it
    linted and given a JSON-LD scope as a product's.
  - **Failure mode for a stored or fetched document.** One tagged `unsoldGoods`
    or `unsold-goods` no longer has a typed variant. It reads as an unknown
    product group, with its payload carried verbatim, and is neither refused nor
    rewritten. A passport that spells the tag the same way in its envelope and its
    payload is unaffected. One that spells it differently (`unsold-goods` in one,
    `unsoldGoods` in the other) reads the same way, but `Passport::validate` now
    reports the mismatch, because the two spellings used to resolve to one typed
    variant and are now two different unknown tags.
  - **Replaced:** `lint_product_group_data` no longer lints a disclosure; call
    `lint::lint_unsold_goods_report`. The AAS projection is no longer reached by
    a passport: `dpp_aas::build_unsold_goods_environment(report, name, value)`
    builds an Environment for a file or an AASX package under an asset key the
    caller chooses (an `AssetIdentity::Named`), with no masking, since a
    disclosure is published in full. It carries the one disclosure submodel; the
    five passport submodels the old route added described a manufacturer and a
    material composition that a disclosure does not have. (#572)

- **A disclosure line's reason is optional, and `unsold-goods` moves to schema
  v2.1.0.** `DiscardedProductLine::reason` is now `Option<DiscardReason>`, and
  `dpp_rules::lint::unsold_goods::DisclosureLineInput::reason_point` an
  `Option<char>`. Annex I note (h) of Impl. Reg. (EU) 2026/2 asks for the reason
  "where applicable", and the Del. Reg. (EU) 2026/296 Art. 2 derogations except
  only the destruction of Annex VII products from the ESPR Art. 25(1)
  prohibition. A line for any other discard, or for one made to prepare products
  for reuse, has no point to cite, and requiring one made it claim a derogation
  that does not exist. `None` is left out of the JSON, so every line written
  before reads as it did, and `reasonDetail` can still say why. Code that builds
  a line wraps the reason in `Some`. The AAS projection leaves out
  `line{n}Reason` for a line without one. Schema v2.1.0 stops requiring `reason`
  on a line; v2.0.0 is unchanged, and a lens carries a v2.0.0 disclosure to
  v2.1.0 as it is. `UnsoldGoodsLintInput` gains `financial_year_start` and
  `financial_year_end`, which the new ordering lint reads (see Fixed). (#568)

- **`CommodityCode` is valid on read, and what a document declares is a
  `DeclaredCommodityCode`.** `CommodityCode` is documented as validated and
  `CommodityCode::parse` refuses anything but 6, 8 or 10 digits, but its
  `Deserialize` was `#[serde(transparent)]` and never called `parse`, so `"abc"`
  read as a code. It now does, as `Gtin` does. A document that is already written
  is another matter: a stored passport read again, or a fetched one signed by
  another operator, has to go on reading and write back unchanged, and the
  envelope has no lens to correct it. So `Passport::commodity_code` and
  `DiscardRecord::cn_codes` hold the new `DeclaredCommodityCode`, which keeps any
  string exactly as written (`as_str`) and answers separately whether it is a valid
  code (`validated()`, `Result<CommodityCode, CommodityCodeError>`). It writes the
  same JSON as a `CommodityCode` and reads what was read before, so no stored
  document changes. Code that sets either field wraps a `CommodityCode` with
  `.into()` or builds a `DeclaredCommodityCode::new(..)`. A malformed code is
  reported where it is used: the registry refuses to register one, and
  `lint_discard_record` flags one. (#575, #576)
- **An end-of-life destruction cites a point of the closed derogation list, and
  only where ESPR Art. 25(1) bars it.** `DeactivationReason::Destroyed` carried a
  `DerogationRef { category: String, act_citation: Option<String> }` that nothing
  in this crate checked, and every destruction had to have one, although the ban
  reaches only the destruction of unsold Annex VII products by an operator it
  applies to. It now
  carries `derogation: Option<Derogation>`, where `Derogation::Point` is a
  `DiscardReason`, a point of Del. Reg. (EU) 2026/296 Art. 2.
  `EolEvent::requires_derogation()` is replaced by
  `EolEvent::missing_derogation(ban_applies)`, which is true for a destruction the
  ban reaches that cites no point. An event written
  with the free-text citation still reads and writes back byte for byte, as
  `Derogation::Legacy`; it is never taken as a derogation, since the text cannot
  be mapped to a point without inventing one. `DerogationRef` stays as that
  read-only history. A build older than this one refuses a `Destroyed` event
  written without `derogation`, since the key is left out then. (#573, #574)

- **Integers beyond ±(2^53 − 1) are refused by canonicalization.** `canonicalize`
  and the `dpp-rules` content hash used to write such an integer as the nearest
  double, so two different integers shared one signed form. Represent larger
  exact values as strings. Migration: a document that carried one no longer
  signs or verifies until its value is a string. (#563)
- **`complianceResult` is no longer a patchable field.** `patch_fields` refuses
  it, since it is a host-computed determination. `lintResult` stays patchable. (#563)
- **A current-format key store with no integrity tag is refused by both open
  doors.** Only a store written before the tag existed can be migrated.
  Migration also refuses a stored public key that does not match its private key. (#563)
- **Policy schemas that cannot be read in full are refused.** A property name
  containing a dot, two declarations of one path with conflicting classes
  (`conformity` and `individual`), a disclosure annotation under an unread keyword,
  or a reference graph past the walk budget yields no policy. (#563)
- **`TransferError` has a `PassportMismatch` variant,** returned when a record for
  another passport is appended to a chain. (#563)
- **The status-list decoder refuses a bitstring past 16 MiB decompressed**
  (`MAX_DECODED_BYTES`). A larger list read before. Migration: a caller that needs
  one passes its own budget to `from_encoded_list_within`. (#563)
- **A compliance determination is bound to the `productGroupData` it was computed
  over.** `ComplianceResult` gains `inputHash`, the content hash of the product group
  key and `productGroupData`, and `Passport::attach_compliance_result` is the way to
  attach one. The first publish refuses a determination whose hash is missing or no
  longer matches the passport's content, so an edit after assessment cannot publish
  under a verdict on the old content. Migration: a draft carrying a determination
  from before this change is reassessed and attached again before it can publish. A
  determination from before this change still reads, and a passport with none still
  publishes. A struct literal of `ComplianceResult` adds `input_hash: None`.
  `dpp-domain` now always enables the `bundle` feature of `dpp-rules`, where the
  content hash comes from, so a default build of `dpp-domain` also compiles
  `serde_jcs`, `sha2`, `hex` and `base64`. (#580)

- **The lineage substantiation rule takes more than one kind of evidence, and
  says which one backed each edge.** Reg. (EU) 2023/1542 Art. 77(7) moves
  responsibility to the second-life operator by operation of law, and a battery
  can reach that operator through several owners or the waste stream without its
  original operator ever handing it over. So a transfer authorised by the
  predecessor's operator is no longer the only evidence:
  - `DerivationEdge::transfer: Option<TransferEvidence>` is replaced by
    `evidence: &[Evidence]`, where `Evidence` is `Transfer`, `WasteHandover`
    (a `WasteHandoverEvidence`: a waste handover on the predecessor, which a
    `repurposing` edge contradicts under Art. 3(31)) or `Document` (a
    `DocumentEvidence`: a type the caller names and a SHA-256). `Evidence` is
    `#[non_exhaustive]`.
  - `check_derivation_substantiation` returns one `EdgeSubstantiation` per edge,
    not a finding per unsupported edge. Its `outcome` is
    `Ok(SubstantiationBasis)` (`PredecessorTransfer`, `PredecessorWasteHandover`
    or `SuppliedDocument`) or `Err(SubstantiationDefect)`, and its
    `evidence_index` names the item the outcome rests on.
  - `SubstantiationFinding` is removed. `SubstantiationDefect::NoTransfer` is now
    `NoEvidence`, and the enum gains `WasteHandoverContradictsOperation`,
    `DocumentTypeMissing` and `DocumentDigestMalformed`.
  - `TransferEvidence` moves from `lineage::input` to `lineage::evidence`, beside
    the two new payloads. Its re-export at `dpp_rules::lineage` is unchanged.

  Migration: wrap a transfer in `Evidence::Transfer` and pass a slice; read
  `outcome` for every edge, and decide which bases your application accepts. A
  document the claiming operator supplied is reported as `SuppliedDocument`, never
  as the predecessor's corroboration. (#499)

- **`TransferChain` is checked on read and on append.** A stored chain that holds
  a record for another passport, a broken operator sequence, a record after a
  pending one, a record with more than one outcome (completed and rejected, for
  instance), or a completion without both signatures now fails to read. That is
  intended: nothing in such a chain says which operator is right, and the chain's
  answer names the responsible operator. A record with two outcomes reports itself
  rejected or cancelled while `current_operator()` counts it as the hand-over that
  happened, and a completion without both signatures reports itself as still
  pending.
  `passport_id`, `original_operator` and `transfers` are private. Read them through
  `passport_id()`, `original_operator()` and `records()`, and read the pending
  record through `pending()`. `complete_pending(attestation)`, `cancel_pending()`
  and `reject_pending()` move that record on, and refuse with the new
  `TransferError::NoPendingTransfer` when nothing is pending. `TransferError` also
  gains `InvalidChain`, which names the passport, the index and `transfer_id` of the
  record that failed, and the reason. The JSON shape is unchanged.

  Migration: code that read `chain.transfers` uses `records()` or `pending()`. Code
  that signed, completed, cancelled or rejected a record by indexing
  `chain.transfers` uses `complete_pending`, `cancel_pending` or `reject_pending`.
  The outgoing operator's `from_signature` is set on the `TransferRecord` before
  `initiate_transfer`, because nothing can add it once the record is in the chain.
  Code that built a chain with a struct literal builds it with `TransferChain::new`
  and `initiate_transfer`, or deserialises it. (#579)
- **Whole-passport filtering drops the root proofs for every audience, and a
  personal-data statement is withheld with the field it describes.** The raw
  filter used to pass `jwsSignature`, `publicJwsSignature`,
  `disclosureSignatures` and `seal` through to any audience allowed to see them,
  and none of them covers the filtered body it sat beside. Migration: a caller
  that serves the filter's output with a proof attaches one that covers the body
  it serves. (#563)
- **The default `patch_fields` refuses content changes once retention is
  locked.** A key outside `RETENTION_MUTABLE_FIELDS` on a `retention_locked`
  passport is refused with a validation error, where the default applied it.
  Migration: a caller that patched a published passport's content through the
  default gets the error instead; only the fields in `RETENTION_MUTABLE_FIELDS`
  stay writable after publication. (#563)

### Added

- **`ProductGroup::product_category_values_any_version` lists every category a
  stored passport may state.** `product_category_values` answers for a new
  passport: the current schema's `enum`. A stored passport is re-validated
  against the version it was written under, so it may state a value since
  withdrawn, such as an electronics `laptop` from before `v1.2.0` or a furniture
  `mattress`. Checked against the current list, such a value read as one no
  passport can state, so a caller narrowing a credential to categories refused
  one that matches stored passports. The new list holds the current values
  first, then each withdrawn one, and is `None` exactly where
  `product_category_values` is, whose documentation now points a caller
  matching stored passports at it. (#561)

- **The obligation calendar reads dates out of a signed ruleset bundle.** With
  `dpp-domain`'s new `bundle` feature, `ObligationCalendar::with_bundle(catalog,
  acceptance)` lays the schedule in a verified bundle's `obligations` section
  over the built-in calendar, so a node learns a new or amended date without a
  crate release. Each entry has an `ObligationEvent`'s wire shape without
  `bundle`, which is filled from the verified manifest, so an entry cannot claim
  an origin. Precedence is by id: a date the build does not hold is added, one it
  holds as `Assumed` is replaced, and any other is kept, because the build's
  rules select their answers by those dates and a calendar announcing another
  would contradict its own publish gate. A bundle date that disagrees with one,
  earlier or later, is recorded as a `ScheduleConflict` in
  `ObligationCalendar::conflicts` instead of being announced. Only a bundle that
  passed `verify_bundle` is read: a compiled-in baseline is refused with
  `ScheduleBundleError::Unverified`, and a schedule with an unknown field, a
  repeated id or an entry that does not parse is refused whole with
  `ScheduleBundleError::Malformed`. A bundle carries the whole schedule, not a
  change to the previous one. Without a bundle, or with one carrying no
  `obligations` section, the calendar is what it was. (#508, #565)

- **`VersionedSchemaRegistry::from_entries`**, a registry holding exactly the
  schemas it is given and none of the product groups', for a family of schemas
  that is not a product group's. The prose gates read it as well as the product
  groups' registry. (#572)

- **Discards of unsold consumer products are modelled, with the documents the
  acts have an operator keep and the yearly disclosure computed from them.**
  `UnsoldGoodsReport` models the table ESPR Art. 24 has an operator publish;
  nothing modelled what the table summarises, or the documentation Art. 24(2) and
  Del. Reg. (EU) 2026/296 Art. 3 require, which since 19 July 2026 conditions
  destroying an Annex VII product under a derogation. The new
  `dpp_domain::unsold_goods` holds:
  - `DiscardRecord`: the date, CN codes, description, units and weight (in
    grams, so the rounding Annex I asks for happens once, on the line), each with
    the estimate marker, whether packaging is included, the derogation relied on
    if any, the operator's short `reason_label`, the `WasteTreatmentOperation`
    delivered to and the `ReceivingOperator`. Every discard is a record, not only a
    destruction under a derogation. A label is chosen from a short list the
    operator keeps, because records share a line of the disclosure when it
    matches (whitespace aside), and a sentence per record would make a line per
    record. Reading is lenient: a malformed record is reported by
    `lint_discard_record`, not made unreadable.
  - A schema for a record offered for storage: `discard-record` v1.0.0 in
    `unsold_goods::document_schemas()` (key `RECORD_SCHEMA_KEY`), beside the
    disclosure's. It is where a CN code that is not 6, 8 or 10 digits, a zero
    weight, a reason outside Del. Reg. (EU) 2026/296 Art. 2, a label over 120
    characters and a misspelt property are turned away; the type itself still
    reads such a record back.
  - `EnterpriseSize` and `EnterpriseSize::is_exempt_on`: ESPR Arts. 24(1) and 25(1)
    end alike, "shall not apply to micro and small enterprises" and "shall apply to
    medium-sized enterprises from 19 July 2030" (`MEDIUM_ENTERPRISES_FROM`). The
    host says which class an operator is; this crate does not hold the headcount
    and turnover that decide it.
  - `EvidenceKind` and `DiscardRecord::required_evidence(size)` /
    `missing_evidence(size, held)`: the delivery and reception documentation of
    ESPR Art. 24(2) and Impl. Reg. (EU) 2026/2 Art. 4 for every record, a
    statement on the treatment where one is stated, and for a derogation the
    Art. 3 documentation. An operator outside Arts. 24(1) and 25(1) on the day of
    the discard is required to show nothing: it discloses nothing for the
    documentation to demonstrate, and the ban a derogation excepts does not bind
    it. That documentation is not one document per point: points (a), (c), (f) and
    (g) accept alternatives and point (d) needs a licence **and** a justification,
    so a requirement is "any of these", and a record's requirements are all of
    them. The statement the operator gives the waste treatment operator (Art. 4) is
    a kind a record may carry and is never required, because the duty is to
    provide it. Art. 3 excepts information the competent authority already holds
    under another act, which this crate cannot know, so a gap is a document the
    act lists, not a breach.
  - `keep_until`, `KeepUntil` and `Disclosure`: the later of five years after the
    discard and five years after the disclosure covering it, with the disclosure
    in one of three states. `Pending` gives `Open`, which never permits deletion,
    so a late discloser's documents are not released early. `NotOwed` (an exempt
    operator, or a year before the first one the Regulation covers) gives five
    years after the discard, where reading it as pending held the documents for
    ever. `MadeOn` gives the later of the two. `DiscardRecord::keep_until(size,
    disclosed_on)` works the state out from the operator's size.
  - `aggregate`: a financial year's records into `DiscardedProductLine`s under
    Annex I. Categories follow Art. 3 (two digits, four for Annex II, via the new
    `dpp_rules::unsold_goods::disclosure::category_of_cn_code`); items sold
    together are filed under every category they name; a line is made per
    category, derogation, label and packaging answer (note (h)); weights are
    summed in grams and rounded once; a total is marked an estimate if any figure
    in it is; and the treatment split is each operation's share of the line's
    weight, in whole percentages that total exactly 100. A line is described in
    the discloser's words (a `LineDescriptions` map from the line's categories to
    its wording, or `CN 6203` where there is none), not by joining the records'
    descriptions, which made a line as long as the year. A record outside the
    year, without a readable CN code or without a weight is returned in
    `Aggregation::excluded` rather than dropped. The disclosing entity and the two
    measures rows stay the discloser's to supply.

  Storing records and documents, enforcing retention and exporting for an
  authority are left to the host. `dpp_rules::lint::unsold_goods` gains
  `lint_discard_record` (an Annex VII discard with no derogation, a derogation on
  a discard that is not an Annex VII destruction, an unreadable CN code, a record
  without weight), and the lint pack is 1.2.0. (#568)

- **`destruction_ban_applies`**, which says whether ESPR Art. 25(1) bars a
  destruction: the product is unsold, a CN code of it is in Annex VII, the day is
  on or after `DESTRUCTION_BAN_FROM` (19 July 2026), and the operator is not exempt
  on it (`EnterpriseSize::is_exempt_on`). A passport says neither whether its
  product was ever sold nor how large the operator is, so the caller supplies
  both. It takes `CommodityCode`s, so a padded code is trimmed and a malformed one
  cannot reach it. Its answer is what `EolEvent::missing_derogation` takes.
  (#573, #574)

### Changed

- The workspace requires at least `serde` 1.0.229 and `anyhow` 1.0.104, where it
  accepted any 1.x release of each, and moves `jsonschema` from 0.60 to 0.61,
  at least 0.61.2. Each is a lowest version, not an exact pin: a consumer still
  resolves the newest compatible release, and one that resolves to minimal
  versions now gets the releases this workspace is tested against. No public item
  names a `jsonschema` type, so the move to 0.61 changes no API. (#600)
- `VersionedSchemaRegistry::validate` reports at most 100 errors for one
  document, where it reported every one. A document with more failures is still
  refused, with the first 100. (#563)

### Fixed

- **`FinancialYear` leaves a start after its end unrefused on the footing that it
  is reported, and nothing reported it.** Its documentation says the check lives
  in `dpp-rules`; there was none. `lint_unsold_goods` now flags a financial year
  that ends before it starts. (#568)

- **The schema diff compared only the root's `required`, so a requirement dropped
  or added below it was reported as no change, and the bump as additive.**
  `diff_schemas` now compares `required` at every level and names a nested one by
  its path (`lines/[]/reason`), so `SchemaDiff::required_added` and
  `required_removed` can hold such paths. The generated `SCHEMA-CHANGES.md` now
  also reads `document-schemas/`, so it shows the disclosure's v2.0.0 → v2.1.0 as
  dropping `lines/[]/reason`, and electronics v1.0.0 → v1.1.0 as requiring
  `repairabilityScore/overall`, which it had not mentioned. (#568)

- **The Annex II heading list had one heading the act does not.**
  `dpp_rules::unsold_goods::disclosure` carried `8527` among the CN headings of
  Annex II to Impl. Reg. (EU) 2026/2, which Art. 3 has filed at four digits instead
  of two. The Annex has 44 headings and no `8527`: the string appears only inside
  the description of 8517 ("other than transmission or reception apparatus of
  heading 8443, 8525, 8527 or 8528"), and the table runs from 8524 to 8528. A
  product with a CN code under 8527 was filed at `8527` where the act has it at
  `85`, and `is_annex_ii_heading`, `chapter_contains_annex_ii_heading`,
  `annex_ii_headings_in_chapter` and `cn_depth_is_correct` answered for a heading
  the act does not list. `8527` is removed, the "45 headings" said in the
  `unsold-goods-format-2026-2` instrument notes and in the module documentation
  is now 44, and a test holds the list to a transcription of the Official Journal
  table.
  The heading had been in the list since v0.19.0. (#570)

- A draft that carries a publication timestamp, or a suspended passport that
  carries none, cannot be published by skipping the mandatory-content gate. (#563)
- Compromise rotation revokes every archived copy of the compromised key, not only
  the newest archive. (#563)
- A qualifier value of `.` or `..` is refused, since URI normalization removes a
  dot segment. A value with dots among other characters, such as `a..b`, is
  accepted. (#563)
- Schema-driven policy classification treats a universal conformity field as a
  floor that a product rule cannot lower. (#563)
- `Passport::co2e_per_unit` and `Passport::repairability_score` are documented as
  the operator's declared values, not as calculated ones, so a host no longer has
  a reason to copy a calculated figure into them. The calculated values are
  `ComplianceResult::co2e_score` and `ComplianceResult::repairability_index`, beside
  the ruleset that produced them. Documentation only. (#581)
- `RETENTION_MUTABLE_FIELDS` said a passport is re-signed after publication. The
  proofs are attached once, at publication, and a re-lint rewrites `lintResult` and
  leaves the signatures as they were. The docs of `PASSPORT_PROOF_FIELDS` and
  `RETENTION_MUTABLE_FIELDS` now say a host serves a view as the payload its proof
  covers, never the live record. `disclosureSignatures` is keyed by disclosure set,
  which the JSON-LD comments in `dpp-vc` and `docs/architecture/DATA-MODEL.md` had
  described as a dotted path or an audience. Documentation only. (#578)

## [0.23.0] - 2026-11-03

### Breaking

- **The lineage rule asked for the predecessor's consent, which no instrument
  requires, and is renamed for what it checks.** `dpp_rules::lineage::consent`
  reported a second-life derivation edge that no transfer of responsibility
  supports as "unconsented", on the reasoning that responsibility "must not be
  assignable by unilateral assertion". Reg. (EU) 2023/1542 Art. 77(7) says
  otherwise: the responsibility "shall be transferred to the economic operator
  that has placed that battery on the market or has put it into service", by
  operation of law, and the battery "shall have a new battery passport linked to"
  the original. The predecessor's agreement is not a precondition, so an operator
  asserting a derivation is assuming responsibility, not assigning it. What the
  rule does is substantiation: it asks whether evidence that the operation took
  place accompanies the claim. A transfer record is that evidence, and the
  Regulation does not require one to exist. A finding called "unconsented"
  invites a caller to go and obtain an agreement no regulation requires; one
  called "unsubstantiated" invites them to find the evidence. (#313)
  - **Removed, with their replacements:** `dpp_rules::lineage::consent` is now
    `dpp_rules::lineage::substantiation`; `check_derivation_consent` is now
    `check_derivation_substantiation`; `ConsentFinding` is now
    `SubstantiationFinding`; `ConsentDefect` is now `SubstantiationDefect`. The
    crate-root re-exports in `dpp_rules::lineage` move the same way, and so do the
    paths through `dpp_plugin_sdk::rules`.
  - **Migration:** rename the imports and the calls. Nothing else changes.
    `DerivationEdge`, `TransferEvidence`, `StatusDefect`, the fields of the
    finding, and the variants `NoTransfer`, `OutgoingAuthorisationMissing`,
    `NotAccepted`, `IncomingOperatorMismatch` and `OperationMismatch` keep their
    names and meaning, because they describe facts about the transfer record. No
    deprecated aliases are left behind: nothing in this repository calls the old
    names outside the rule's own tests.
  - **The behaviour does not change.** The rule still reports an edge unless the
    caller found a transfer record authorised by the outgoing operator, accepted,
    and naming the same operation and the same incoming operator. A missing record
    is an unsubstantiated claim, not a breach of Art. 77(7). Whether the rule
    should keep demanding the outgoing operator's authorisation, which a lawful
    second-life operator may be unable to obtain, is #499.
  - The doc comments and the lineage design document that called an edge
    "consented to" say "substantiated" instead.

- **`RegistrySyncPort::notify_transfer` answers with a `TransferReport`, not a
  `RegistryRecord`.** A notification amends a record that already exists, so
  what the registry says about it is whether it took the notification, not where
  a registration stands. Answering with a `RegistryRecord` forced an adapter to
  carry a refusal inside a `RegistryStatus` the port had no name for, and left a
  caller unable to tell an acceptance from a state nobody recognised, so one
  that closed on anything it could not read recorded a handover the registry may
  never have taken. `TransferReport` has one variant per thing a caller does
  next: `Accepted`, `AlreadyHeld` (a replayed idempotency key: an earlier attempt
  got through), `Processing` (received, not yet applied), `Refused { reason }`,
  and `Unrecognised { state }`. `Accepted`, `AlreadyHeld` and `Refused` settle a
  notification; `Processing` and `Unrecognised` end in a resend, which is safe
  only under a stable key, so the port now says an adapter sends
  `TransferRecord::transfer_id` as the registry's idempotency key. A replay is
  then answered `AlreadyHeld`, which is how a notification whose first answer was
  lost, unreadable or unrecognised is settled without a second one reaching the
  registry. **Migration:** an implementation returns a `TransferReport` and sends
  the idempotency key; a caller closes the notification on `Accepted` and
  `AlreadyHeld`, stops on `Refused`, and keeps it open, sending it again under the
  same key, on `Processing` and `Unrecognised`. The ghost still answers
  `NotFound`.

- **A registration refuses an operator or facility identifier with no EN 18219
  clause 6 route.** `RegistrationPayload::validate` returns the new
  `RegistryValidationError::NoClause6Route` when the operator's or the facility's
  scheme is not `lei`, `duns` or `gln`. An `eori`, a `vat`, a `did` and a `national`
  code are well formed, and `OperatorIdentifier::validate` and
  `FacilityIdentifier::validate` still accept them, but none has a clause 6 route
  this build can establish: an EU-wide VAT number has no ICD, none was found for an
  EORI number, and a DID is scheme 8 only with a credential a register has issued.
  A proof of registration the registry sent is **not** held to this, since refusing
  the registry's own document would refuse something nobody here can rewrite.
  **Migration:** register under an LEI, a D-U-N-S number or a GLN. (#494)

- **`ResponsibleOperator` and `FacilitySnapshot` gain an `identifier` field.** It is
  `Option<ActorIdentifier>`, so a struct literal of either needs `identifier: None`.
  Documents do not change: the field is `#[serde(default)]` and is not written when
  it is `None`, so a stored record reads as before and is written back with the
  same bytes, which a signed passport and a signed transfer chain need. (#494)

- **The battery content table answers as of a battery's facts, not its category
  alone, and the publish gate refuses when a fact it needs is missing.** Guidance
  row 19, `dueDiligenceUrl` (Annex XIII point 1(d)), was `NotApplicable` for EV,
  LMT and industrial batteries with no way to say that Art. 48(1) makes the report
  due from 18 August 2027. It now follows the placing-on-market date, and from
  that date it is owed unless Art. 47 takes the battery out of the due diligence
  chapter: an operator declaring itself under the turnover threshold (first
  paragraph), or a battery already on the market before being re-used,
  repurposed or remanufactured (second paragraph). It is not a plain `Mandatory`
  from that date, which is how the Commission's guidance reads: that would have
  refused both exempt cases, including every second-life passport, since Art.
  77(7) gives such a battery a new passport with a later placing date. The
  turnover limb is a declaration, never a figure, so an amendment to the
  threshold changes no code. Changes to the public API:
  - `passport_content::annex_xiii_requirement`, `mandatory_fields` and
    `fields_not_applicable` take a `BatteryFacts` (the placing date, the
    second-life limb and the operator's declaration). A row with nothing
    scheduled ignores it.
  - `Requirement` gains `Exempt`, for a battery the law excuses from a duty its
    category carries, and `Undetermined(MissingFact)`, for an answer that turns
    on a fact the caller did not give. An `Exempt` field is neither required nor
    flagged; an `Undetermined` one is never an exemption, and the gate refuses it.
    Because `Undetermined` carries a value, `Requirement` is no longer a
    fieldless enum, and a cast of one with `as` no longer compiles.
  - `BatteryData` gains `due_diligence_operator_scope`, so a struct literal of it
    needs `due_diligence_operator_scope: None`. Documents do not change: the
    field is optional and is not written when it is `None`.
  - `Passport::check_mandatory_content` and `check_category_content` refuse an
    EV, LMT or industrial battery that does not carry its placing date (on the
    envelope or as `placedOnMarketDate`) unless it is second-life, and from
    18 August 2027 one that does not carry `dueDiligenceOperatorScope`. There is
    one error per missing fact, naming every field waiting on it, so this is one
    rule for every such obligation rather than a side effect of one row. Nothing
    lawful is refused: a passport has to exist once the battery is placed on the
    market, and a draft prepared before then is not published. The gate also
    refuses a record whose two placing dates disagree, because `transition_to`
    does not run `validate`, which already did.

  **Migration:** pass `BatteryFacts::default()` where no facts are known, and
  expect `Undetermined` for row 19. Match the two new `Requirement` variants.
  Publish EV, LMT and industrial batteries with their placing date, and from
  18 August 2027 with `dueDiligenceOperatorScope`. (#404)

### Added

- **Every pull request records itself in this file, or says why it does not.**
  Of the 23 pull requests merged between 0.22.0 and 0.23.0 that Dependabot did
  not open, 10 were cited here by number, so nothing could show that every
  merged change was described, or that every entry described a change that
  merged. A pull request now adds an entry under `[Unreleased]` citing its own
  number or an issue its body closes. A change that needs none carries the
  `no-changelog` label and a `No changelog: <reason>` line in its body.
  `.github/workflows/changelog.yml` enforces this and re-runs when a label
  changes, and `scripts/changelog-check.test.sh` proves each refusal in
  `just check`. (#558)
- **`dpp_rules::batteries::due_diligence`, battery schema v2.10.0, and the facts
  the content table reads.** `due_diligence_scope` answers Art. 47 and Art. 48(1)
  for one battery as a `DueDiligenceScope` (`ExemptSecondLife`,
  `PlacingDateUnknown`, `NotYetBinding`, `OperatorScopeUndeclared`,
  `ExemptBelowTurnoverThreshold`, `Required`), from the placing date, a
  `DueDiligenceSecondLife` and an `OperatorScope`. `DUE_DILIGENCE_REQUIRED_FROM`
  is 18 August 2027. `battery_facts::BatteryFacts` carries the three facts, and
  `passport_content::undetermined_fields` lists each field whose answer waits on
  one, with the `MissingFact` it waits on. Battery schema v2.10.0 adds
  `dueDiligenceOperatorScope` (`subject` or `belowTurnoverThreshold`, labelled
  `conformity`), carried by `BatteryData::due_diligence_operator_scope` as a
  `DueDiligenceOperatorScope`; a v2.9.0 record reads through unchanged. The
  battery plugin accepts v2.10.0 and reports a missing fact at create time as
  `battery.annex_xiii.<field>_missing`, so a draft learns what the publish gate
  will ask before it gets there. (#404)

- **`ObligationCalendar`: which dated obligations take effect between two
  dates.** `ObligationCalendar::new().between(from, to)` returns the
  `ObligationEvent`s in that window, both days included, ordered by date and
  then by id. Each event has a stable `id`, its `date`, an `ObligationKind`
  (`PassportStart`, `ContentRequirement`, `MinimumShare`, `Restriction`), the
  citation that fixes the date, a one-line summary, the product group and
  categories it reaches, and its `DateBasis`, so an `Assumed` date is never
  mistaken for a deadline. It reads two sources: every act's passport start date
  in the instrument catalog (`from_catalog` takes a caller's own), and the
  changes the rule modules schedule. Each battery rule module that selects its
  answer by date now lists those changes as `SCHEDULE`
  (`dpp_rules::batteries::schedule::ScheduledChange`), built from the same
  constants the rule applies, so the two cannot disagree: the due diligence report
  (18 August 2027), the Art. 8(2) and 8(3) minimum shares (2031 and 2036) and
  the two Annex I lead dates. There is no clock: the caller passes the window. A
  change with no date is not an event, so the Art. 8(1) declaration floors, which
  are only the earliest that duty can begin, are left out with the reason
  recorded. A new gate in `dpp-tests` fails when a `CalendarDate` constant in
  `dpp-rules` is on no `SCHEDULE` and not listed with a reason, when a `SCHEDULE`
  does not reach the calendar, or when a file listing one carries no ✅
  COMPLIANCE-PIN. (#507)

- **The registry's web client was read again (2026-10-20), and the task list's
  sort is now a constant.** Both the acceptance and the production build of the
  client were read; their API surface is identical, twenty-one calls. What it
  settles:

  *The dashboard's sort syntax.* `sort` is `<field>,<direction>`, and the client
  asks for `submittedAt,desc` on every read until a column is chosen, so a task
  just submitted is on the first page. That value is now
  `TASKS_SORT_NEWEST_FIRST`, `Observed` in `ENDPOINT_BASIS`, so a caller can ask
  for newest first and read the front of a long list rather than both ends of
  it. The offered columns are `submittedAt`, `type`, `displayName` and `status`,
  pages count from `0`, and a read that sends no `sort` is not observed. The
  constant's docs say the client's request is not a promise about what the
  registry honours, so a caller relying on the order checks it.

  *What it does not settle, and cannot.* The client has no call that transfers
  responsibility for a passport and none that reads a registered record, so
  `TRANSFER_PATH_TEMPLATE` and `STATUS_PATH_TEMPLATE` stay `Assumed` and their
  docs now say they were looked for again and are absent. A transfer
  notification's reply is therefore not observable from this source, and neither
  is whether that route honours an idempotency key: the header is set by one
  interceptor, on `POST`s to the enrolment and registration paths only, and the
  docs on `IDEMPOTENCY_KEY_HEADER` now say exactly that, and that a key names one
  body.

  `LAST_READ`, which dates every `Observed` route and header in the table, is
  now `2026-10-20`. It dates the routes and the header only: the response
  fields, status vocabularies and error codes documented beside them were read
  on 2026-10-14 and keep that date, since a response is shown only to a
  signed-in session.

- **`RegistrySyncPort::find_submission` recovers a submission whose handle was
  lost.** `SubmissionAcknowledgement::AlreadyHeld` leaves a caller with a
  submission it cannot poll: a replayed key is answered with the conflict and not
  with the submission, and the port could say that handle had to be recovered
  without offering a way to. The new method takes the `RegistrationRequest` and
  answers with a `SubmissionLookup`: `Found { correlation_id, report }`,
  `NotFound { exhaustive }`, `Ambiguous { candidates }`, or `Unsupported`. A
  match is by the unique product identifier the passport was submitted under,
  which is what the registry reports each passport against, and never by
  position. An identifier is not unique to a passport, since a successor can be
  submitted under its predecessor's, so more than one submission reporting it is
  `Ambiguous` and the lookup does not choose. The method has a default that
  answers `Unsupported`, so an existing implementation still compiles.
  `GhostRegistrySync` answers `NotFound { exhaustive: true }`.

- **`RegistrySyncPort::confirm_submission` checks a handle a person supplied.**
  `find_submission` cannot settle every case: several submissions reporting one
  identifier are `Ambiguous`, and a submission the lookup could not place is
  `NotFound`, which leaves someone reading the right correlation identifier off
  the registry's own interface. Taking their word for it is how a passport comes
  to hold another passport's registration, and a typo is enough. The new method
  takes the `RegistrationRequest` and the handle and reads the submission back
  from the registry, answering with a `SubmissionConfirmation`: `Confirmed {
  report }` when the submission reports this passport's unique product
  identifier (with what became of it, read in the same step), `Mismatch {
  reported }` when it was read and reports other identifiers or none,
  `StillChecking` when the registry has not finished with it and so reports no
  passport yet, `Unlisted { exhaustive }` when no submission with that handle was
  found among the records read, and `Unsupported`. Only `Confirmed` licenses
  recording the handle (`is_confirmed`). A match is by the identifier and nothing
  else, and an identifier is not unique to a passport, so `Confirmed` says the
  submission reports it, not that it is the only one that does. The method has a
  default that answers `Unsupported`, so an existing implementation still
  compiles. `GhostRegistrySync` answers `Unlisted { exhaustive: true }`.

- **`authenticate_access_credential_with_reason` refuses with the reason as a
  type.** `authenticate_access_credential` reported every refusal as
  `VerificationResult::InvalidSignature` carrying prose, so a caller that wanted
  to tell a presenter what to fix matched on text, and the text of two of the
  refusals names the `kid` and the document, which the presenter chose. The new
  function returns an `AuthenticationFailure`: `NoMatchingKey`,
  `SignatureDoesNotVerify`, `Unverifiable`, `NotTypedAsCredential`,
  `MalformedPayload`, `IssuerMismatch` and `NotACompactJws`. It runs the same
  checks in the same order, and `authenticate_access_credential` is now that
  function with the reason folded into a `VerificationResult`, with the same
  prose, so the two cannot disagree about a token. `NoMatchingKey`'s `document`
  and `kid` are `None` when the document has no `id` or the token no `kid`; the
  prose still prints `(no id)` and `(none)` for them.

- **`ActorIdentifier`: an operator or facility identifier, typed by EN 18219
  clause 6 scheme.** An operator or a facility is named by a free `scheme` string
  and a value, and none of the strings says which of the clause 6 schemes it is.
  `dpp_domain::ActorIdentifier` does: **scheme 6** (clause 6.2), an identifier in a
  scheme registered under ISO/IEC 6523, carried with its ICD, and **scheme 7**
  (clause 6.3), a GLN carried with the GS1 Application Identifier that says
  whether it names a party (417) or a physical location (414), so the two are told
  apart by what the identifier says and not by where it was found. (#494)
  - `ActorIdentifier::from_legacy` is the one place a legacy `(scheme, value)` pair
    is read. `lei` is scheme 6 under ICD 0199, `duns` is scheme 6 under ICD 0060,
    and `gln` is scheme 7, a party at an operator and a location at a facility.
    **Everything else is `ActorIdentifierError::Unmapped`, never a guess:** an
    EU-wide VAT number has no ICD, none was found for an EORI number, and a `did`
    is scheme 8 only with a credential a register has issued, which is not
    modelled. `Unmapped` is not a validation failure of the identifier.
  - **The envelope's identifiers are typed additively.** `ResponsibleOperator`'s
    Annex III point (k) identifier and `FacilitySnapshot` each carry an optional
    typed `identifier` beside their legacy strings, which stay readable
    indefinitely. `actor_identifier()` on each uses the typed field when there is
    one, and reads the legacy pair through `from_legacy` otherwise. A document that
    carries an `eori`, a `vat` or a `national` code still reads, and says it is
    unplaced when asked.
  - `OperatorIdentifier::actor_identifier` and `FacilityIdentifier::actor_identifier`
    in `dpp-registry` give that reading of a registry identifier, and
    `require_clause_6` is the refusal above. The registry types keep their wire
    strings: the registry's own wire format is not one this crate can change on a
    guess.
  - **Reading is not issuing.** The constructors check a value's shape, an LEI under
    ICD 0199 and nine digits under 0060. A document read from JSON is held to its
    shape only, so a signed passport carrying a value this build would not have
    issued is still read, and `ActorIdentifier::validate` asks again.
  - **A scheme this build does not know is read, not refused.** Any `scheme` other
    than `icd` and `gs1`, and a `gs1` identifier under an AI other than 417 or 414,
    is read as `ActorIdentifier::Unrecognised` and written back member for member,
    so a passport from a build that knows scheme 8, scheme 9 or AI 416 still reads
    here and keeps its signed bytes. `validate` refuses it
    (`ActorIdentifierError::UnrecognisedScheme`), and `en_18219_scheme` and `value`
    return `None` for it. A known scheme in the wrong shape is still refused.
  - In the passport's JSON-LD context, `identifier` under `facility` and under
    `responsibleOperator.operator` is a JSON literal (`@json`), carried whole:
    its members depend on its scheme, and as terms an identifier in a scheme
    this build does not know would be dropped from the linked-data form.
  - A facility's malformed LEI or D-U-N-S number is reported as
    `RegistryValidationError::InvalidFacilityId`, not as a malformed GLN.
  - The ICD is checked for shape, four digits, and not against the Registration
    Authority's list, which this crate does not hold. AI 416, the GLN of a
    production or service location, is left out until something settles whether a
    facility may be named by it.
  - The LEI and D-U-N-S checks now live in `dpp_rules::common::identifier`
    (`is_valid_lei`, `is_duns`), where the registry and the typed identifier both
    read them. The registry's behaviour is unchanged.
  - `Gln` now serialises as a bare string and refuses an invalid one on
    deserialization, as `Gtin` does.

- **`PassportRepository::find_by_product_identifier` finds every passport
  carrying an identifier, at every level.** A scheme 3 DID can stand for a
  model, a batch or an item (EN 18219:2026 clause 5.4.1), and a scheme 2
  identification link names one item or carries its own level inside the link
  (clause 5.3.2), so for either the identifier is the whole key. No method found
  such a passport once it carried a batch or a serial: `find_by_identifier`
  with no batch and no serial answers the model-level record only, and
  `find_by_carrier` needs a carrier qualifier, which a caller holding only a
  link or a DID does not have. The new method matches the identifier alone and
  returns a `Vec`, with no status filter, as its siblings do: an amendment
  carries the identifier forward, and a withdrawn passport must still be found.
  For a GTIN it returns every passport of the product. It has a default body
  that scans `list()`, so no implementation breaks; a real store should index
  the identifier. (#409)

- **`ProductGroup::product_category_values` lists the categories a passport in
  a group may state.** A credential may narrow itself to product categories,
  and since 0.20.0 `ProductGroupData::product_category` reads the one a passport
  states, so the scope is enforceable on a read. Nothing could check a category
  list before a credential was signed: the catalog's `productCategories` is a
  curated subset, not the legal domain, and the table naming each group's
  category property lived inside a test. The method answers the `enum` of that
  property in the group's current embedded schema, and `None` for a group with
  no category axis (aluminium, mattress, textile, toy, unsold goods) and for
  `ProductGroup::Other`. An issuer can now refuse a category no passport in the
  named groups can state, rather than sign it into a credential where it admits
  nothing.
  The table moved out of the test, and the catalog drift guards read the method.
  (#510)

### Changed

- **The minimum supported Rust version is 1.99, from 1.96.** The toolchain this
  repository builds and tests with moves to 1.99.1, the latest stable release,
  and `rust-version` follows it, so CI still enforces the floor every crate's
  README states. Every dependency is at its newest compatible release, and
  `jsonschema` moves to 0.60, which this workspace uses internally only.

### Fixed

- **The members of battery `materialComposition` and electronics
  `criticalRawMaterial` were labelled `public` inside arrays that are
  `restricted`.** Battery's `anodeMaterial`, `cathodeMaterial` and
  `electrolyteMaterial` are `restricted` because Annex XIII point 2(a) of
  Regulation (EU) 2023/1542 places the detailed composition of the cathode, anode
  and electrolyte in the tier for persons with a legitimate interest and the
  Commission, yet the `name` and `casNumber` of the `materialComposition` they
  share said `public`. Electronics' `criticalRawMaterials` is `restricted`, and
  the `name` and `countryOfOrigin` of its members said `public`. No audience's
  view changed: the serving filter drops an array whole for an audience that may
  not see its class, so the labels disagreed without leaking. **Battery schema
  v2.9.0** and **electronics schema v1.5.0** label those members `restricted`.
  Each is a label-only version, and its lens passes a document through
  untouched. A released schema is never edited, so a passport written against
  v2.8.0 or v1.4.0 keeps its policy and the bytes its signatures cover; a new
  passport is written against the new version. (#405, #424)
  - **Electronics: the tier is this schema's own to set.** Regulation (EU)
    2024/1252 Art. 28 and 29 reach permanent magnets in a closed list of
    products, and a smartphone or tablet is neither on it nor an electric motor
    rated at 0,12 kW or more (Art. 2(47)); no act recorded for the product group
    makes the critical raw materials such a device contains public. `restricted`
    is the conservative reading, and it matches the array and the `casNumber` and
    `weightGrams` beside the two members that moved.
  - **Why this could not be done before.** A definition's members are also
    recorded under their bare name, as a fail-closed floor for a reference the
    policy walk cannot follow, so two definitions that share a member name share
    one key, which resolves to the more restrictive of their classes.
    `every_declared_property_resolves_to_its_own_class` held that key to the
    declared class exactly, so relabelling one definition's member failed whenever
    another definition in the schema declared the same name more openly: battery's
    `criticalRawMaterial` for `name` and `casNumber`, electronics' `repairCriterion`
    for `name`. A floor key now has to be no looser than the declaration, and a
    position is still exact. **No policy code changed.** The new test
    `no_shipped_schema_refers_to_a_definition_from_a_construct_the_collector_skips`
    asserts that no shipped schema has a `$ref` the walk does not follow, so the
    floor answers for no real position, and it fails the day one does.
    `the_relabelled_members_are_restricted_and_their_twins_are_not` runs the
    collision on the shipped schemas, in both directions: the restricted member is
    withheld from an anonymous reader and its public twin is not withheld with it.
  - **One observable change.** A lookup by bare leaf name alone,
    `ProductGroupAccessPolicy::disclosure_for_field("name")`, now answers
    `Restricted` for these two versions where it answered `Public`: a leaf asked
    without its parent is ambiguous, and ambiguity resolves to the stricter class.
    The filter always has the full path and is unaffected.
  - The nesting test's list of known faults is now empty.

- **Battery `criticalRawMaterial.weightGrams` and `.countryOfOrigin` were
  `public`, and no provision makes them so.** They are the quantity and origin
  records of Article 49(2), points (d) and (c), of Regulation (EU) 2023/1542:
  supply-chain due diligence documentation that an operator keeps for
  authorities and shares with its immediate downstream purchasers, with due
  regard for business confidentiality (Article 52(1) and (2)). What is public is
  the Article 52(3) report on the due diligence policy, which Annex XIII point
  1(d) makes accessible and `dueDiligenceUrl` carries. Annex VI Part A point 10
  and Annex XIII point 1(b), which make the critical raw materials present
  public, name neither a quantity nor an origin, and neither does the
  Commission's data-point guidance. The label was never decided: it was written
  down as the class the filter already applied when nested properties were first
  annotated, after the array above them became public. A public weight in grams
  of a named material also restated what `materialComposition.weightPct`
  withholds. **Battery schema v2.9.0** labels both `restricted`; a critical raw
  material's `name` and `casNumber` stay public. **This changes what an anonymous
  reader receives of a v2.9.0 battery passport:** its critical raw materials
  carry no weight and no origin. A passport written against v2.8.0 or earlier
  keeps its classes and the bytes its signatures cover. A consumer that rendered
  either field from the public view will not find it on a v2.9.0 passport.
  (#498)
  - The doc comment on `CriticalRawMaterial` named the Critical Raw Materials Act
    as the source of the type; it now names Article 49(2). Electronics v1.5.0
    labels both fields `restricted` too (it already did for `weightGrams`).

- **An identification link with a non-ASCII character passed validation.**
  `https://exämple.com/item` and `https://example.com/ü` were both accepted as an
  EN 18219 scheme 2 identifier: each has a host and no whitespace, and nothing
  looked at what the characters were. EN 18219:2026 clause 4.3.2 makes a unique
  identifier an ISO/IEC 646 string and, as a URI, percent-encoded, and a link
  stored raw and the same link stored percent-encoded would be two identifiers for
  one product. Both are now refused, **with the remedy and without converting
  anything**, because the identifier stored has to be the one that is printed: a
  non-ASCII character in the host is written in its ASCII (punycode) form, and any
  other character outside printable ASCII is percent-encoded. (#489)
  - `dpp_rules::common::identifier::check_web_url` says which rule a link breaks,
    in a `WebUrlRejection`, as `check_did` does for a DID. `is_absolute_web_url` is
    now `check_web_url(url).is_ok()`, so it too is false for these.
    `ProductIdentifier::identification_link` and the plugin SDK both use it.
  - `ProductIdentifierError` gains `NonAsciiHost` and `NotPrintableAscii`, each
    carrying the link and the first character at fault. The enum is
    `#[non_exhaustive]`, so this is not breaking.
  - **Reading is not issuing.** A document carrying such a link still **reads**,
    as it is. The product identifier is in the signed public view, so a passport
    carrying one can arrive from another operator, signed and unrewritable, and a
    reader that refused it would refuse correct data permanently and report a node
    that had not upgraded as having tampered with it. The plugin refuses the link
    the next time the passport is written, naming the field and the remedy. A
    value that is not a web URL at all is still refused on read, as it always was.
    **What this does not cover:** a write path that builds a passport from a body
    without going through the plugin's validation does not meet the rule, since
    typed reading cannot tell a write from a read.
  - **Only printable ASCII is checked.** The rest of RFC 3986 is not: an ASCII
    character it does not allow unencoded, such as `<` or `|`, is still accepted.
    Whether plain `http` is admissible and what the structured form requires are
    EN IEC 61406-1 and -2, which this check does not attempt.

- **A framed passport's JSON-LD no longer drops everything a product group
  adds.** The context defined a term for the product identifier beneath
  `productGroupData` and for nothing else there, so a JSON-LD 1.1 processor
  dropped every other key, and everything inside it: the chemistry of a battery,
  the composition of a textile. A consumer reading the `ld+json` form saw the
  envelope and none of the product data. `productGroupData` now carries a scoped
  context holding a term for every field of every embedded product-group schema
  version, at the position the field occupies. (#487)
  - The terms are **generated from the schemas** whenever the context is built,
    not listed, so a field added to an embedded schema has a term without anyone
    writing one. A schema construct the reader does not follow
    (`patternProperties`, a conditional, a map keyed by the document, a recursive
    reference) fails the build instead of leaving fields without terms.
  - A term's IRI is `dpp:productGroupData.` and the field's dotted path, such as
    `dpp:productGroupData.anodeMaterial.name`. It names this library's concept and
    nothing about any other vocabulary. The IRI identifies a position in the group
    data, not a group, so two groups that declare the same field at the same path
    share one term.
  - Every scope sets `@propagate: false`, so a term is active at exactly the
    position its key occupies and not beneath it. `productIdentifier`, whose terms
    are written by hand because `gtin` names GS1's vocabulary, is unchanged.
  - **The context is larger.** It is inline in every framed passport and grows
    from about 1.6 KB to about 26.3 KB, or 0.6 KB to 4.3 KB compressed, with the
    envelope's terms in the next entry. Hosting it at a URL would avoid that, and
    is a commitment this crate does not make.
  - `jsonld_product_group_terms.rs` holds the context to the schemas without the
    generator's help: every field of every schema version has a term at its
    position, and every term is a field of some schema. The PyLD oracle now also
    expands, for every embedded schema version, a framed passport carrying every
    field that schema declares, and allows nothing dropped beneath
    `productGroupData`.

- **The members of a framed passport's own objects no longer drop either.** The
  same defect, one level up. The envelope had a term for `manufacturer`,
  `materials`, `complianceResult` and every other key, and none for what is
  inside them, so a processor dropped the manufacturer's name, each material's
  weight, the findings of a compliance result and everything else nested in the
  envelope. The oracle listed the five it could see (`manufacturer`, `materials`,
  `applicableInstruments`, `co2ePerUnit`, `repairabilityScore`); its fixture
  passport leaves the rest unset, which hid that the gap was wider: the
  compliance result, the lint result, the facility, the responsible operator, the
  seal, and the derivation and component references had no terms beneath them
  either. All twelve now do. (#488)
  - A term's IRI is `dpp:` and the member's dotted path from the envelope, such
    as `dpp:manufacturer.name` and `dpp:facility.scheme`, and every scope sets
    `@propagate: false`, as `productGroupData`'s does. `facility.scheme` and the
    product identifier's `scheme` are different things and stay different terms.
  - **Two members are carried whole as JSON literals**, as `personalData` is: the
    compliance result's `receipt`, which holds whatever a calculation recorded,
    and `disclosureSignatures`, which is keyed by the path of the field each
    signature covers. Neither's keys are terms. `disclosureSignatures` was a plain
    term, so a processor dropped every signature in it and left an empty node.
  - These objects are Rust types, so the terms are a table
    (`jsonld/envelope_terms.rs`), not generated. `jsonld_envelope_terms.rs` holds
    it to a passport whose every nested object has every field set, built as struct
    literals: a type that gains a field stops compiling there until the field is
    named, and then the term is what fails. It checks both ways, a member with no
    term and a term for a member that does not exist.
  - The PyLD oracle now expands a passport with every nested envelope object set
    for each responsibility basis, and **allows nothing to drop**: the listed gap
    and the check that notices when it closes are deleted, and the register's
    JSON-LD row lists no deviation.
  - What this cannot see: an enum that carries data and gains a variant this
    test never builds. `ResponsibilityBasis` is the only one on the envelope, and
    the test builds every variant it lists.

- **Doc comments, two strings a caller can see, and a regulatory document asserted
  dates that no source in the repository backs.** Textile's "~Q2 2027 adoption,
  compliance ~2028–2029", aluminium's "~2030", tyres' "~2029", furniture's
  "~2028–2031", construction's "~2028–2032" and the laptop repairability act's
  "~2027" came from no source we hold. The Commission's working plan,
  COM(2025) 187, gives textiles, aluminium and tyres an indicative delegated-act
  adoption year of 2027 and furniture 2028; the construction instrument record
  leaves that passport undated, because CPR Art. 22(7) dates it at 18 months after
  the Art. 75(1) delegated act, which is not adopted; and the plan has no laptop
  row. Each now says what its source says, and a year appears only where the plan
  gives one. (#503)
  - **Two strings change.** The `regulation` of the laptop and washing-machine
    repairability bases lose "(expected ~2027)" and "(expected ~2026)", which makes
    them match the displays basis, which never carried a year. Nothing in this
    repository asserts on either.
  - The washing-machine note no longer calls its 2026 act a "repairability index
    delegated act". The plan lists household washing machines for ecodesign and
    energy-label requirements and does not say whether they carry one.
  - The comment on `BatteryData::battery_passport_number` told readers to expect an
    implementing act "~2026" and to accept a UUID v4 until then. The field has been
    superseded since schema v2.7.0 by the passport's data carrier identifier
    (Art. 77(3)), and the comment now says so.
  - `docs/regulatory/REGULATORY.md` repeated the aluminium and construction claims
    and says the same as the code now does.

## [0.22.0] - 2026-10-16

### Breaking

- **`dpp_rules::canonical::content_hash` takes a type parameter.** It is now
  generic over `T: Serialize + ?Sized`, so a caller can hash a typed value
  without converting it to a `serde_json::Value` first (see Changed). A call
  passing a `&Value` compiles and hashes as before. **Migration:** where the
  function is named as a value and the argument type cannot be inferred, write
  `content_hash::<serde_json::Value>`. (#473)

- **`KeyStore::migrate_if_needed` is no longer public.** It could only ever
  return `false` outside this crate: `KeyStore::open` refuses every store that
  needs migrating, so a caller never held one to pass it. Its public existence
  suggested a second way to upgrade a store, and the error a write to an
  unmigrated store returned pointed at it. That error now names
  `open_and_migrate`. **Migration:** open the store with
  `KeyStore::open_and_migrate`, which upgrades and re-opens it. (#474)

- **An SD-JWT VC names its Holder, and its reader says whether it wants Key
  Binding.** `dpp_vc::sd_jwt_vc::issue` takes the credential's own claims as one
  `Issuance` (`issuer`, `vct`, `issued_at`, and `holder_key`, an Ed25519 public
  key or `None`) in place of its last three arguments. `verify` takes a fifth,
  `key_binding`: a `KeyBindingPolicy` requires a Key Binding JWT, and `None`
  now refuses a token that carries one (`SdJwtVcError::UnexpectedKeyBinding`),
  since RFC 9901 clause 4 says a Verifier that expects an SD-JWT MUST find the
  last segment empty. **Migration:** wrap the three arguments in `Issuance {
  ..., holder_key: None }`, which issues what was issued before, and pass `None`
  to `verify`. See Added. (#430)

- **`sd_jwt_vc::verify` refuses a credential that discloses a claim the profile
  keeps out of Disclosures.** draft-ietf-oauth-sd-jwt-vc-19 clause 2.2.2.3 says
  `iss`, `nbf`, `exp`, `cnf`, `vct`, `vct#integrity`, `aka_vcts` and `status`,
  with their sub-claims, MUST NOT be included in Disclosures. RFC 9901 clause 9.7
  only advises an Issuer against it. A credential where one of them, or a part of
  one, arrived in a Disclosure is refused with `SdJwtVcError::DisclosedClaim`.
  A Disclosure the Holder withheld cannot be seen, so keeping these claims in the
  clear stays the Issuer's half of the rule. (#430)

- **An SD-JWT VC holds its passport under one claim.** `sd_jwt_vc::issue` used to
  merge the passport's root members into the credential's claims. It now writes
  `iss`, `vct`, `iat` and, for a bound credential, `cnf` at the root, and the whole
  passport under `passport` (`sd_jwt_vc::PASSPORT_CLAIM`). The merge left the
  credential's claim names to the passport schema, and one collided: a passport's
  lifecycle `status` became the credential's `status`, which the profile registers
  as the reference to a Token Status List and tells a Verifier to check
  (draft-ietf-oauth-sd-jwt-vc-19 clauses 2.2.2.3 and 2.4). Every credential in the
  oracle corpus carried `"status": "draft"` in the clear. An `exp`, `nbf`, `cnf` or
  `aud` in a passport would have collided the same way. Nested, no passport member
  can be read as a claim of the credential, whatever a later schema adds, and the
  claims the issuer sets are no longer walked for concealment at all, so the list of
  names that were exempt from it is gone. `verify` still returns every claim of the
  credential: a caller reads the passport from `claims["passport"]`.
  **Migration:** read the passport from `passport`, not from the root. A credential
  issued before this change carries the passport's `status`, a string, at the
  root, and `verify` now refuses it (`SdJwtVcError::MalformedStatus`, below), so
  issue it again. (#435)

- **`sd_jwt_vc::verify` refuses a `status` claim that is not an object.** The
  profile registers `status` for a reference to a Token Status List, and
  draft-ietf-oauth-status-list-21 section 6.2 gives its value as an object. Nothing
  follows the reference yet, so the shape is all that can be held to; a string
  where a status mechanism is expected is refused as `SdJwtVcError::MalformedStatus`
  instead of passing for one. The draft has a row in the standards register. (#435)

- **A framed passport's `id` is `urn:uuid:<id>`.** `frame_passport` writes the
  passport's `id` as `dpp_vc::passport_iri` gives it, so a reader of the
  `ld+json` form sees `urn:uuid:01a1…` where it saw the bare UUID, and
  `strip_context` turns it back. Only an `id` spelled as a `PassportId`
  serialises (lower-case, hyphenated) is rewritten. `id` still aliases `@id`, so
  the context still layers after `credentials/v2` and `did/v1`. **Migration:** a
  caller that stamps `context_value()` onto a passport itself, rather than calling
  `frame_passport`, writes `id` as `passport_iri(id)` too; left as a bare UUID it
  is a relative IRI, which names nothing. See Fixed for why.

- **A key is named by its own thumbprint, and every signature names the key
  that made it.** Until now, verification methods were named by position. The
  current key was always `#key-1`, and archived keys were renumbered whenever a
  revoked one dropped out, so after a rotation `#key-1` named a different key. A
  token's `kid` sits in its protected header and can never be rewritten, so the
  name it carries has to be fixed too. (#376, #370)

  **DID documents** (`build_did_document`):
  - each verification method is a `JsonWebKey` (W3C Controlled Identifiers
    v1.0) instead of `JsonWebKey2020`, which was a Community Group type;
  - `@context` is `https://www.w3.org/ns/did/v1` plus
    `https://www.w3.org/ns/cid/v1`, instead of the `jws-2020` suite context;
  - each method's `id` is the DID, `#`, and the key's RFC 7638 SHA-256
    thumbprint in RFC 9278 URI form:
    `did:web:…#urn:ietf:params:oauth:jwk-thumbprint:sha-256:…`;
  - the JWK gains `kid`, the same thumbprint URI, and `alg`, the identifier the
    key signs under.

  **Signing.** `jws::sign` and `jws::sign_typed` take the `kid` as a parameter,
  because what it must be depends on how the token is verified:
  - a passport JWS or a VC-JWT carries the absolute DID URL of the verification
    method. VC-JOSE-COSE requires `kid` to be an absolute URL to a verification
    method when `iss` is absent, and the old hex fingerprint was not one;
  - an SD-JWT VC carries the thumbprint URI alone, which is the `kid` of its
    entry in the issuer metadata's `jwks` (`draft-ietf-oauth-sd-jwt-vc-19`
    clause 4.2).

  **Verification.** `resolve_verification_key(did_document, jws)` replaces
  `extract_key_by_fingerprint` and `extract_primary_public_key`, which are
  removed. It returns a key only when all of these hold:
  - the `kid` without its fragment is the document's `id`, and the method's
    `controller` is that same DID (Controlled Identifiers v1.0 §3.3);
  - `assertionMethod` references the method;
  - the JWK is Ed25519;
  - a fragment that is a thumbprint URI is the key's own;
  - a JWK that declares an `alg` matches the header.

  A token without a `kid` is refused rather than checked against a default key.

  **`alg` stays `EdDSA`, and verification now also accepts `Ed25519`.** RFC 9864
  deprecates `EdDSA` in favour of `Ed25519`, but lets a documented operational
  requirement keep it. Two apply: the European Commission's DSS validator maps
  only `EdDSA` for JOSE, and the W3C VC-JOSE-COSE test suite signs its fixtures
  with it. The keystore is unchanged.

  **New public items:** `did_for`, `PublicKeyInfo::thumbprint_uri`,
  `KeyAlgorithm::{jwk_thumbprint, thumbprint_uri, published_jwk}`,
  `ED25519_ALG` and `JWK_THUMBPRINT_URI_PREFIX`.

  **Migration:**
  - Pass a `kid` to `sign` / `sign_typed`:
    - for a token verified through a DID document,
      `format!("{}#{}", did_for(base_url), store.public_key(key_id)?.thumbprint_uri()?)`;
    - for an SD-JWT VC, the `thumbprint_uri()` alone.
  - Replace `extract_kid_from_jws` followed by `extract_key_by_fingerprint` or
    `extract_primary_public_key` with `resolve_verification_key`.
  - Code that read `#key-1` as the current key should read
    `authentication[0]`.
  - A token signed before this release names its key by the old hex
    fingerprint and no longer verifies. Sign it again. No keystore migration is
    needed.

- **An access credential is typed as a VC-JWT, and a verifier requires the
  type.** VC-JOSE-COSE asks for `typ: vc+jwt` and, when present, `cty: vc`, and
  `sign_access_credential` set neither. It now sets both.
  `authenticate_access_credential` refuses a token whose `typ` is absent or
  names anything else, or whose `cty` names anything but `vc`. A signature by
  the issuer's key is authentic whatever it signs, so without the type a
  passport proof or an SD-JWT VC from the same key could be offered as a
  credential: the explicit typing RFC 8725 §3.11 recommends. Both headers are
  read as RFC 7515 §4.1.9 says, case-insensitively and with or without
  `application/`. (#374)

  `jws::sign_typed` gains a `cty` parameter, after `typ`. **Migration:** pass
  `None` where no `cty` is wanted; re-sign access credentials issued before this
  release.

- **A credential's status entry carries `statusPurpose`.** Bitstring Status
  List v1.0 requires it as a string, and its test suite checks every entry for
  one, but `CredentialStatus` had no such field, so a verifier could not tell a
  revocation list from a suspension list. `CredentialStatus::status_purpose` is
  now required, and an entry without it does not deserialise.
  `check_revocation` answers only an entry whose purpose is `revocation`, which
  is exported as `REVOCATION_PURPOSE`, and returns `Indeterminate` for any other
  purpose, whatever the bit says. (#375)

  **Migration:** set `status_purpose` on every `CredentialStatus`, `"revocation"`
  for a revocation list.

- **The battery rules follow the Commission's guidance v2.0, and
  `co2ePerUnitKg` is optional.** The battery passport guidance *Digital
  Batteries Passport — data points by category* was reissued as v2.0 on 15
  August 2026. Compared line by line with v1.0, which the rules were written
  against, its obligations differ in rows 19 to 23 only. (#389)
  - **The four recycled-content shares** of Annex XIII point 1(e) (cobalt,
    lithium, nickel and lead recovered from waste) move from `Mandatory` to
    `NotApplicable` for EV, LMT and industrial batteries. v2.0 has them not
    filled or displayed as of February 2027, to be applied in line with
    Article 8 and its delegated act. The publish gate stops requiring them, and
    `passport_content::fields_not_applicable` now reports them when a passport
    of those categories carries them.
  - **The due diligence report** (row 19) stays `NotApplicable`. v2.0 now
    gives a date rather than a missing format: Art. 48(1) applies from 18
    August 2027, when the row becomes `Mandatory`. The rules carry no dates, so
    that switch is still to be made.
  - **`co2ePerUnitKg` is no longer required**, in a new battery schema v2.8.0,
    and is `NotApplicable` for the same three categories.
    `BatteryData::co2e_per_unit_kg` is `Option<f64>`. The guidance defers the
    carbon footprint declaration of Annex XIII point 1(c), and a per-unit
    figure is not that declaration anyway: Art. 7(1)(d) expresses it per kWh of
    the total energy over the battery's expected service life.
  - A v2.7.0 record reads forward unchanged through a pass-through lens, and
    keeps any `co2ePerUnitKg` it carries. A reader built before this release
    cannot read a v2.8.0 passport that omits the field. That break is taken now
    because no passport has been issued.

  **Migration:** wrap `co2e_per_unit_kg` values in `Some`. Stop sending the four
  recycled-content shares and `co2ePerUnitKg` for EV, LMT and industrial
  batteries.

- **`BackupReceipt::content_hash` has a definition, and the in-memory back-up
  follows it.** The hash is SHA-256 of the RFC 8785 canonical form of the
  passport, as lower-case hexadecimal, which is how the new archive port
  defines its own. Until now the field said only "SHA-256 of the stored
  payload", and `InMemoryBackup` hashed plain `serde_json` output. That differs
  from the canonical bytes for most documents, so a hash computed the old way
  no longer matches the receipt for the same, unchanged passport, and
  `BackupCopyPort::verify` reports a mismatch. `sha2` and `hex` are no longer
  optional dependencies of `dpp-domain`, so the `sha2` and `hex` features they
  implied are gone. (#387)

  **Migration:** recompute any expected hash taken from an earlier
  `InMemoryBackup` receipt, or from a digest of raw JSON, before passing it to
  `verify`. An adapter that fills `content_hash` hashes the canonical form.
  Remove `sha2` and `hex` from any `dpp-domain` feature list.

- **A field that can hold personal data is refused unless the operator says
  what is held, and the personal data itself is never in the passport.** ESPR
  Art. 10(1)(e) forbids storing customer personal data in a passport without
  explicit consent under GDPR Art. 6, and the Toy Safety Regulation (EU)
  2025/2509 Art. 20(10) and the Detergents Regulation (EU) 2026/405 Art. 22(h)
  say the same. GDPR was cited nowhere in this workspace, and nothing refused
  anything. The Batteries Regulation has no such provision, so a battery
  passport answers to GDPR alone, and to its Art. 78(h) requirement of a high
  level of privacy. That matters most for batteries, because Annex XIII point 4
  records each unit's use, accidents included. (#261)
  - **Consent can be withdrawn, and a passport cannot be erased from.**
    Withdrawal obliges erasure where no other legal ground remains (GDPR Art.
    7(3), Art. 17(1)(b)). A published passport is signed, frozen, archived,
    copied to a back-up provider and kept by every reader who fetched it. So
    personal data a passport is not required to carry stays out of it,
    whatever its basis. The new `personal_data` module documents the
    reasoning, and `docs/architecture/PERSONAL-DATA.md` records what it was
    chosen over: a stated position alone, a content lint, a consent-only
    statement, the data inside the passport, and the archive port.
  - **Schemas mark the fields.** `"x-personal-data": true` marks
    operator-written free text describing one item's life after sale. Battery
    v2.8.0 (new in this release, so edited in place) marks
    `usageHistory.negativeEvents` and `usageHistory.operatingConditions[].note`,
    the only free text in the individual-battery tier. A new **textile v1.4.0**
    marks `repairHistoryUrl`, a log of repairs to one specific item, and is
    otherwise identical to v1.3.0, which an identity lens carries forward.
    Content an act requires is not marked, such as battery Annex XIII point
    2(b)'s spare-part contacts. Neither are measurements: storing them is the
    obligation, and GDPR Art. 17(3)(b) keeps them out of erasure's reach.
  - **`Passport` gains `personal_data`** (`"personalData"`), a map from a marked
    field's dotted path to a `PersonalDataStatement`. Every statement asserts
    that the field's value carries no personal data beyond what the governing
    act requires the passport to carry. It then says either that nothing
    related is held (`{"held":"nothing"}`), or that it is held outside the
    passport in an erasable record: `{"held":"outside","lawfulBasis":…,
    "record":…}`, with a closed `LawfulBasis` of the six GDPR Art. 6(1) points.
    The operator's passport signature covers the statement. On the wire the key
    is additive: optional, and omitted when empty. Its JSON-LD term is typed
    `@json`, because the field-path keys are neither terms nor IRIs and
    expansion would otherwise drop every statement.
  - **`validate_passport` refuses**, through the new `check_personal_data`, a
    marked field with a value and no statement, a statement about an unmarked
    field, and an `outside` statement with an empty record. Where a governing
    act admits customer personal data only with explicit consent, it also
    refuses any other basis. It never reads what a field says.
  - **Instrument manifests say which acts set that condition.** `Instrument`
    gains `customer_personal_data`, recorded on ESPR, toys and detergents.
    `InstrumentCatalog::customer_personal_data_for` resolves it through
    `parent`, so an ESPR delegated act carries ESPR's. A passport is governed by
    the acts it records. When it records none, the acts bound to its product
    group govern instead.
  - **`redact_passport` shows a statement only to audiences that see its
    field, and never to the public.** `personalData` is classed `Individual` in
    `PASSPORT_FIELD_DISCLOSURE` as the fallback for a consumer using the raw
    filter.
  - **A new port, `PersonalDataPort`**, holds the records: `store`, `fetch`,
    `records_for` and `erase`. Erasure removes the content and keeps a
    tombstone, which can still relate to the item's owner and is protected
    accordingly. A retried erasure returns the first receipt. `records_for` lists every
    record held for a passport, so one whose identifier was lost on the way
    back from `store` can still be found and erased. A record is never part of
    the back-up copy, the archive or any passport view. `InMemoryPersonalData`
    implements it under `test-utils`.

  **Migration:** add `personal_data` to any exhaustive `Passport` literal and
  `customer_personal_data` to any exhaustive `Instrument` literal. A passport
  that writes a marked field must also write its statement. Write textile
  passports at v1.4.0.

- **`DigitalLink::parse` holds every AI value to GS1's dictionary, and reads the
  scheme and the host as the grammar has them.** Until now a value was checked
  for its maximum length and, if the AI was all `X`, for CSET 82, and nothing
  else. A 17-digit SSCC, a GLN with letters in it, and a GLN or SSCC with a wrong
  check digit all parsed, and the README's own SSCC example had a wrong check
  digit. GS1's syntax engine refuses every one of them. Now each value is held
  to its AI's components: the minimum and maximum length, the character set of
  each component (digits, CSET 82, CSET 39, CSET 64), the modulo-10 check digit
  where the dictionary names `csum`, the check character pair where it names
  `csumalpha`, the four leading digits of a GS1 Company Prefix where it names
  `gcppos1` or `gcppos2`, and the filler `0` of `zero`.
  - **AI 415 is refused without AI 8020**, which the dictionary declares as its
    only requisite and which the grammar's `payTo-path` requires.
  - **A malformed percent escape is an error**, where it was read as literal
    characters; so is a value whose bytes are not UTF-8.
  - **A host is checked against the URI grammar**: a registered name, an IPv4
    address or a bracketed IPv6 literal, with digits for a port. A user name and
    an `@` are refused, and so is an empty host.
  - **`http://` is accepted**, with the grammar's four spellings of the scheme,
    where only `https://` was. The scheme is kept as written, so a link builds back
    to its own base.
  - **Each path segment is held to the grammar's characters.** A segment of the
    custom path stem is RFC 3986's `pchar`, where a raw space, `"`, `<` or a
    character beyond ASCII had been taken into the resolver base as written. From
    the primary key on no segment may be empty, where `/01//…` had been read as
    `/01/…`, and a value may not hold a character no URI holds raw, such as `<`
    or `>`, which the grammar writes only as escapes and which CSET 82 had let
    through. GS1's syntax engine refuses the empty segments and the characters no
    URI holds; it does not hold a stem to `pchar`, so a stem with `[`, `]` or a
    malformed escape is recorded as a case where GS1's syntax engine is not the
    evidence.
  - A GTIN of fewer than 14 digits is still read and padded, as before.

  `DigitalLinkError` gains `ValueTooShort`, `OutsideCharset`, `InvalidCheckDigit`,
  `InvalidCheckPair`, `InvalidCompanyPrefix`, `NonZeroFiller`, `MissingQualifier`,
  `InvalidHost`, `MalformedPercentEscape` and `InvalidPathSegment`
  (the enum is `#[non_exhaustive]`). `AiSpec` gains `components` and `requisites`,
  and the crate exports `Component`, `CharKind` and `required_qualifier`.
  `percent_encode` now escapes everything outside RFC 3986's unreserved set, where
  it left `!&'()*+,;=:` raw: the grammar spells those as escapes, so a carrier
  with such a character in a serial is built differently, and reads back the same.

- **`Disclosure::claim_name` returns an `Option`, and an SD-JWT Disclosure is
  either of two kinds.** RFC 9901 has a second Disclosure, the two-element
  `[salt, value]` of clause 4.2.2 for an array element, and the type now holds
  both. An array element has no name, so `claim_name()` is `None` for it, and
  `is_array_element()` tells the kinds apart. `DisclosureError::NotATriple` is now
  `NotATripleOrPair`, since a pair is no longer an error, and `SdJwtError` gains
  `WrongDisclosureKind`. Nothing outside the module's own tests and `dpp-vc`'s
  read a name.

- **`SdJwt::parse` and `disclosed_payload` refuse four tokens they used to
  accept.** A segment after the last `~` that is not a compact JWS is refused as
  `SdJwtError::MalformedKeyBinding`. A `_sd_alg` anywhere but the top level is
  refused as `SdJwtError::NestedHashAlg`. An `_sd` array holding anything but
  strings carries no digests, so a Disclosure that only it could have matched
  leaves the token refused as `UnusedDisclosures`. A Disclosure named `_sd_alg`
  is refused as `DisclosureError::ReservedClaimName`, and `Disclosure::new` and
  `with_salt` refuse the name too. **Migration:** none for a conformant token,
  which is read as before. Each of the four was not one. A claim called `_sd_alg`
  can no longer be concealed, at any depth. See Fixed for what each lost. (#426)

- **`SdJwt::present` returns a `Result`, and refuses two presentations it used
  to make.** A token that carries a Key Binding JWT is refused as
  `SdJwtError::KeyBindingAttached`: an Issuer provides an SD-JWT, not an
  SD-JWT+KB, and a Holder MUST reject one (RFC 9901 clause 7.2), where `present`
  used to forward its Key Binding JWT, made over some other selection of
  Disclosures, unchanged. A selection holding a Disclosure that neither the
  Issuer-signed JWT nor another one chosen refers to, such as an array element
  chosen without the array, is refused with what `disclosed_payload` says of it,
  `UnusedDisclosures` (clause 7.2 step 2); it used to be presented, and a Verifier
  then refused the whole token. **Migration:** handle the `Result`. A selection
  that includes every Disclosure on the way down to the claims wanted presents as
  before. (#426)

- **`dpp-vocab` permits a term somebody read, not a whole namespace.**
  `VocabularyRegister::verdict` used to permit any IRI beginning with a verified
  vocabulary's namespace, so `https://ref.gs1.org/voc/Totally_Made_Up_Term` was
  permitted on the strength of GS1's `gtin` having been read. A namespace is a
  prefix, and reading a vocabulary's publication does not read each definition in
  it. Every record now carries `terms`, the list of terms read, each with `iri`,
  `readOn`, `source` and `finding`, and only a listed term is permitted. `gtin`
  is the one entry today. A verified vocabulary's namespace IRI on its own is
  still permitted, since declaring a prefix defines no term; a test of the
  JSON-LD context's `gs1:` declaration relies on it. A term may be listed at an address outside the
  record's namespace, provided no other record claims it. Tests hold every entry
  to a well-formed IRI, a real date no later than the record's `checkedOn`, a
  speakable vocabulary, and no address under another record's namespace.
  **Migration:** a caller that emits a third-party IRI must find it listed. The
  refusal is the new `Verdict::TermNotRead`; the remedy is to read the term's
  definition and add it to the record, not to widen the namespace. A record
  deserialised from JSON needs a `terms` key (`[]` for none), and `Vocabulary`
  gains a `terms` field and a `read_term` method.

- **A `dpp-vocab` record needs a `pins` key.** `Vocabulary` gains `pins`, the
  upstream state a record's findings were read at, which `just vocab-drift`
  observes (under Added). **Migration:** a record deserialised from JSON needs a
  `pins` key (`[]` for none).

- **A registry submission reports each passport by its identifier.**
  `SubmissionReceipt::registration_identifiers`, one identifier per passport in
  submission order, is replaced by `results: Vec<PassportResult>`. Each result
  names the unique product identifier it is about, its product group, its
  `outcome` (`PassportOutcome`: `ACCEPTED`, `REJECTED`, or unrecognised), and
  the registration identifier (IR (EU) 2026/1778 Art. 8(8)) or the registry's
  `errorCode`. The registry's User Guide (v1.02 and v1.03, chapter 6.2.2)
  describes a completed request that way, and its web client, read on
  2026-10-14, reads each passport's row of a registration task under exactly
  those names, except the registration identifier, which it does not show and
  is named by us. Position was our guess, and a failure report lists only the
  passports that failed, so the n-th result is not the n-th passport.
  `SubmissionReceipt::result_for` finds one by identifier.
  `REGISTRATION_ERROR_CODES` lists the 22 codes the client knows a wording for.
  **Migration:** read `results` and match on `unique_product_identifier`. (#98)

- **A registry state this crate does not know is kept, not refused.**
  `SubmissionOutcome` and `RegistryStatusCode` gain `Unrecognised(String)`, which
  is what an unknown wire value now deserialises to, instead of failing the whole
  reply. Neither vocabulary is published: the outcome names are what the web
  interface shows, and Art. 4(4) and Art. 10(1) of IR (EU) 2026/1778 imply record
  states the status codes do not name. An unknown outcome is not terminal, so a
  caller keeps polling rather than settling a submission that may have
  succeeded. Because of that, both spellings the registry's web client was seen
  using on 2026-10-14 read as finished: a task's `status` (`SUCCESS`,
  `FAILURE`) and its `outcomeResult` (`SUCCEEDED`, `FAILED`); a value is
  written in the `status` spelling. `RegistryStatusCode` is now `#[non_exhaustive]` and has a
  `wire_str`. Both types lose `Copy`, and `SubmissionOutcome::is_terminal` and
  `wire_str` take `&self`. **Migration:** add a wildcard arm to a `match` on
  `RegistryStatusCode`, and clone where a copy was implied. (#98)

- **`RegistryAuthority` is `#[non_exhaustive]` and names a stand-in.**
  `RegistryAuthority::StandIn` is a registry a consumer runs itself to exercise
  its own registration path, and `RegistryEndpoint::stand_in(origin)` builds an
  endpoint for one, shaped like the Commission's. Without it the only labels
  available were the EU's own and `National(..)`, each a false statement about
  a stand-in. **Migration:** add a wildcard arm to a `match` on
  `RegistryAuthority`. (#98)

- **`ENDPOINT_BASIS` and `PRODUCT_SCHEME_BASIS` are slices.** Both were
  fixed-length arrays, so declaring a route or mapping a scheme changed their
  type. **Migration:** none for iteration or `len()`; a binding that named the
  array type names `&[(&str, RegistryBasis)]`. (#98)

- **`RegistrationPayload::validate` and `RegistrationSubmission::validate`
  refuse what the registry's guide says it refuses.** The unique product
  identifier must be an `https://` URL with a host and no port other than 443
  (`RegistryValidationError::InvalidProductIdentifierUrl`); the guide names a
  missing `https://` and a non-permitted port, and does not say which ports are
  permitted, so only the default one passes. Two passports in one submission
  must not share an identifier (`DuplicateProductIdentifier`, naming both
  positions). **Migration:** a payload or submission that validated before may
  not now; nothing that validates now would be accepted less by the registry.
  (#98)

- **`RegistrySyncPort` polls the registry by the registry's own handles.**
  Submitting does not register: the registry accepts a submission for checking
  under a correlation identifier and generates the passport's registration
  identifier only once the check succeeds (IR (EU) 2026/1778 Art. 8(7)–(8)).
  The port had one call for both and polled with this crate's `PassportId`, a
  value the registry never received. Now `register` returns a
  `SubmissionAcknowledgement` (`Accepted { correlation_id }`, or `AlreadyHeld`
  when a replayed idempotency key says an earlier attempt got through without
  saying under which handle); `check_submission(correlation_id)` returns a
  `SubmissionReport` (`Processing`, `Registered { registration_id }`,
  `Refused { reason }`, or `Unrecognised { state }`, which is not terminal); and
  `check_status` and `notify_transfer` take the registration identifier.
  `RegistryRecord` carries `registration_id` in place of `RegistryIdentifiers`,
  which listed four identifiers as assigned by the registry when it assigns one;
  the type is removed. `RegistryStatus` describes a registered record only:
  `Pending` and `Rejected` were states of a submission and are now
  `SubmissionReport::Processing` and `Refused`, and a status the type does not
  name arrives as `Unrecognised(String)`. `GhostRegistrySync` accepts under a
  placeholder handle and knows of nothing afterwards. **Migration:** keep the
  correlation identifier `register` returns and poll with it; store the
  registration identifier from `Registered` and pass it to `check_status` and
  `notify_transfer`; treat `AlreadyHeld` as a submission to reconcile, not one
  to resend. (#98)

- **`RegistrationRequest` carries the batch and the item serial.** `batch_id`
  is the passport's `batch_id` at batch and item level, where IR (EU) 2026/1778
  Art. 8(4) and 8(5) link it, and `None` at model level. `item_serial` is the
  serial the passport's carrier prints (`Passport::effective_carrier_serial`)
  at item level, and `None` above it. Without them an adapter had no batch to
  link, and nothing to build an item identifier from but the passport's
  internal id, which matches no label. **Migration:** a struct literal of
  `RegistrationRequest` adds `batch_id: None, item_serial: None`. (#98)

- **`RegistryEndpoint` points at the hosts the registry's interface calls.**
  The registry's runtime configuration, read on 2026-10-14, sends the
  interface's API calls to `reg.product-passport.ec.europa.eu` (`reg.acc.…` for
  the test environment), its dashboard to `reg.…/dashboard`, and its sign-in to
  `auth.…`. The published `registry.…` address serves the interface, and every
  request this crate built went there. `sandbox()` and `production()` now use
  the API hosts, the token URL sits on the authentication host (its path is
  still ours), and a new `dashboard_base_url` field carries the dashboard
  service. **Migration:** a struct literal or stored configuration of
  `RegistryEndpoint` adds `dashboard_base_url`. (#98)

### Added

- **`just vocab-drift` names the vocabulary records whose source has moved.**
  A `dpp-vocab` record rests on somebody having read another organisation's
  publication, and that can change without a commit here; the last re-check found
  that seven of the ten records it looked at had moved. Every record now carries `pins`, the upstream
  state its findings were read at: the newest commit on a repository or on a
  path in it, a repository's latest release tag, or the SHA-256 of a document
  served at a URL. The recipe observes each pin again and exits 1 on a
  difference, on a pin it cannot observe, or on a cited URL that answers 404 or
  410. A redirect is reported and does not fail, and a refusal or timeout is
  reported as unverified rather than failing, so a flaky network does not make it
  cry wolf. It is not part of `just check`, since it depends on other people's
  servers. A pin only says a record is due a reading, never that it is wrong.
  Tests hold every pin to the shape its kind requires, a real date no later than
  the record's `checkedOn`, and require every `verified` record to pin something.
  Six records are pinned (seven pins), each to the narrowest thing whose change
  would matter, such as a release-notes file rather than a directory of regenerated
  artefacts.

- **A Holder can choose what to present by claim path.**
  `SdJwt::digests_for_paths` takes the claims wanted as `ClaimPath`s and returns the
  digests of the Disclosures that reveal them, ready for `present` and
  `present_with_key_binding`. Until now the only way from a claim to its digests was
  `digests_for_claim`, which matches a name at any depth: it could not name a nested
  claim with the claims above it, and could not name an array element at all.
  - **A path** is the syntax of draft-ietf-oauth-sd-jwt-vc-19 clause 5.6.1, which is
    also the claims path of OpenID for Verifiable Presentations: names, non-negative
    integers for one array element, and `null` for every element.
    `ClaimPath::from_json` reads `["degrees", null, "type"]` as written. No
    conformance to the draft is claimed.
  - **It reveals the claim and what leads to it.** A nested claim brings the claims
    above it and no others. A path to a container returns that container's own
    Disclosure, and what is hidden inside it stays hidden. A claim in the clear needs
    none, and naming it is not an error. Never a sibling, never another element.
  - **A position is the one in the array as the Issuer made it.** With `[a, b, c, d]`
    and `a` and `c` hidden, `2` is `c`, not the `d` a Verifier would see third. A
    decoy (clause 4.2.5) is not an element and does not count. This is exact for a
    token holding every Disclosure the Issuer made. A token already presented in
    part cannot tell a withheld element from a decoy, so positions after one move;
    the documentation says so.
  - **It fails closed.** A path that selects nothing is `SdJwtError::ClaimNotInToken`,
    naming the path, and nothing is returned for the others. The two libraries it was
    read against differ: one returns nothing for the whole request, the other ignores
    the path and presents the rest.
  - **It checks its own work.** The result must read as a Verifier will read it, each
    path must select what plain navigation of the fully processed payload does, and
    each must still find its claim in the presentation. A failure is
    `SdJwtError::SelectionDisagrees`, a defect in this crate and not a property of
    the token.
  - **Into an SD-JWT VC, a path starts at `passport`.** `sd_jwt_vc::issue` holds the
    passport under `sd_jwt_vc::PASSPORT_CLAIM`, so a member of it is reached as
    `["passport", "productGroupData", "cathodeMaterial"]`. A path written from the
    passport alone names nothing in the credential, and choosing by it is refused
    with `ClaimNotInToken`.
  - **Evidence.** The RFC's section 5.2 and Appendix A.3 presentations are rebuilt
    from their issued tokens by path. A property test builds random trees with random
    hiding and compares the result to a model that finds the Disclosures a path needs
    while it builds the token. And the oracle replay has this crate choose the
    Disclosures for 145 presentations the TypeScript library made and 93 the Kotlin
    library made, from the same paths, with no disagreement. Neither library places a
    decoy ahead of a real array element (they append them), so that one case rests on
    a unit test and on how processing removes a placeholder with no Disclosure.

- **The Critical Raw Materials Act is recorded, as an act that owes content to
  the passport another act requires.** `PassportObligation` gains
  `IncludedIn { basis }`, and the new `crm-act-2024-1252` instrument uses it.
  Art. 28(6) says that for a product in the Act's closed list that another Union
  act requires a passport for, the Art. 28(4) magnet information *"shall be
  included in that product passport"*. The Act creates no passport and displaces
  none, so `NotRequired` was literally true of it and hid the duty; it had been
  filed as a list of materials. The instrument records the duties of Arts. 28
  and 29, the dates as corrected, and that Art. 31 is not product content. (#314)
  - **It is unbound on purpose.** No product group this catalog models is on the
    Art. 28(1) list. The nearest case is Regulation (EU) 2026/1738, whose vehicle
    passport must carry the Art. 11 information that reaches the same magnets and
    whose recital 37 calls it the sector-specific implementation. Whether that
    displaces Art. 28(3) to (7) under Art. 28(8) is a legal reading, and the
    record does not make it.
  - **`IncludedIn` is for an operative duty only.** Regulation (EU) 2025/40
    recital 70 says a passport *"should"* carry packaging information, which binds
    nobody, so that act stays `NotRequired`.

- **A plugin for mattresses.** `product-group-mattress` serves the `mattress`
  group, which was split out of furniture with a schema and a typed payload and
  no plugin, so nothing made its compliance determination. Furniture's plugin
  cannot serve it: it requires a `productType` that a mattress payload does not
  carry. The checks are furniture's without that field, plus the
  `primaryMaterial` enum, which a test holds equal to the schema's. The group had
  been listed as deliberately unplugged with the reason "no plugin yet", which
  was a gap and not a decision, and `docs/architecture/PLUGIN-HOST.md` had
  explained it away; both are corrected. (#354)

- **Two tripwires for claims the repository made about itself.**
  - `crate_graph.rs` holds the crate graph in `CONTRIBUTING.md` to the
    manifests, edge by edge, with `[dependencies]` and `[dev-dependencies]` kept
    apart. It also refuses `axum`, `tokio`, `tower`, `sqlx`, `redis` and
    `reqwest` in any crate's `[dependencies]`, and all but `tokio` in
    `[dev-dependencies]`. The same ban now covers every product group plugin,
    directly and through `plugins/Cargo.lock`, where it had no home. The graph
    had six wrong entries and a rule its own tree broke, and nothing noticed for
    five releases. The manifest reader fails on any form it cannot parse rather
    than skipping it. (#349)
  - `plugin_version_lockstep.rs` holds the plugins' version equal to the
    workspace's. See the entry under Fixed. (#354)

- **A port for the archive of a passport's historical versions.** `ports::archive`
  adds `ArchivedVersionPort`, the functionality EN 18221:2026 clause 4.2 calls
  archiving: the version a change replaces is kept, append-only, for the
  passport's lifetime, so the passport as it stood at any earlier moment can be
  retrieved. Core could not express it. `BackupCopyPort` holds one copy and has no
  method that takes or returns a series, so a back-up provider had nothing in core
  to implement for the back-up half of clause 4.2, and a deployment that kept
  versions had to use a trait of its own.
  - `archive` takes the passport id, the document and the instant it was
    superseded, and returns an `ArchiveReceipt` carrying the version's hash.
    `versions` lists them oldest first. `version_at` answers which was current at
    an instant, half-open on `superseded_at`.
  - A retry is safe: archiving a version already held returns its original
    receipt. A version that would precede the latest, or share an instant with a
    different one, is refused.
  - The document is a `serde_json::Value`, not a typed `Passport`. An archive is
    evidence, and reading a document through a struct drops what the struct does
    not know, which changes its hash and the signature over it.
  - The port returns whole documents and applies no disclosure policy. The caller
    does, since clause 4.2 gives an archived attribute the same access restriction
    as the current one.
  - It is separate from `BackupCopyPort` by shape, not by actor: a back-up
    provider implements both. The Regulation's own text asks the back-up only for
    the most up-to-date version. Holding history there is what the presumption of
    conformity under the standard costs, and the docs say so rather than calling it
    a legal requirement.
  - **One document carries one hash in either port:** SHA-256 of the RFC 8785
    canonical form, as lower-case hexadecimal, the definition
    `BackupReceipt::content_hash` now has (see Breaking).
  - `InMemoryArchive` ships with the `test-utils` feature, which now enables
    `dpp-rules/bundle` for the canonical hash.

  Not covered: a bound on how far behind a back-up may lag (clause 4.5), though the
  receipt's `archived_at` against `superseded_at` is the means to measure it; and
  any no-op implementation, deliberately, since one that kept nothing would make a
  deployment look as if it archived.

- **A standards register, and a tripwire that holds the code to it.**
  `docs/architecture/STANDARDS.md` records the IETF, W3C, GS1, IDTA and ETSI
  specifications the repository cites. ISO/IEC and IEC standards are not yet
  covered. For each specification it gives:
  - the revision cited;
  - its status as last read, and the date of that read;
  - where the code uses it;
  - the evidence behind that use: the RFC's own test vectors, an external
    validator, a delegated crate, or unit tests;
  - whether conformance is claimed.

  Law stays in the instrument manifests.

  `standard_citations.rs` holds the IETF rows to the code, with four rules:
  - every `RFC NNNN` and `draft-ietf-…` cited anywhere in the repository must
    have a row;
  - an obsoleted specification may be cited only with a `kept:` reason;
  - a draft must be cited with its revision and must claim no conformance;
  - a row nothing cites fails, so the register cannot go stale.

  A fifth rule covers every row of both tables: each must have a status and a
  `YYYY-MM-DD` date for the read that gave it.

  A sixth holds a conformance claim to its evidence. A `Yes` must name
  repository paths that exist, and cannot rest on unit tests alone. The register
  now says what a claim must state: its class, its scope, its known deviations,
  that it is self-declared, and evidence that is not circular. A claim lives only
  in its row's `Conformance claimed` cell.

  The test reads a file, not the IETF, so it cannot see a status change. For
  that, the Pre-Release Checklist gains a step that re-reads every row at its
  source. For the W3C, GS1, IDTA and ETSI rows, that re-read is the only check
  on whether they are still cited.

  The first read found three things:
  - **RFC 9864** (October 2025) updates RFC 8037. It deprecates the JOSE `alg`
    value `EdDSA`, which every JWS here carries, in favour of `Ed25519`.
    What this release does about it is under Breaking above.
  - **ETSI TS 119 612** V2.4.1 has been published, while `trusted_list` cites
    V2.3.1.
  - **IDTA-01001** is at revision 3-2, while `dpp-aas` cites 3-0.

  It also establishes one status that had never been stated: the `did:web`
  method specification is a W3C Community Group document marked `unofficial`,
  not a W3C standard.

- **The JAdES module's headers are checked against ETSI's own JSON Schema, and the
  register's JAdES row now makes a claim.** The module's tests check its output
  against this repository's own reading of ETSI TS 119 182-1, and the DSS oracle
  judges one signature. Annex B of V1.2.1 is normative and names ETSI's JSON
  Schemas for the protected header. They are now vendored, under their
  BSD-3-Clause licence, and every header shape the builder emits at B-B is
  validated against `19182-protected-jsonSchema.json` in `just check`.
  - `x5c` with `x5t#S256`, which is the form the EU profile of Implementing
    Regulation (EU) 2026/248 asks for, and `x5t#S256` alone, pass, each with and
    without a content type.
  - Nine broken headers fail: no `alg`, no certificate reference, no signing time,
    both `iat` and `sigT`, the SHA-1 `x5t`, and four wrong types. Dropping `iat`
    from the builder, or adding `x5t`, fails the check with the schema's own
    message.
  - **ETSI's published schema cannot be applied as written.** It declares
    `contentEncoding: base64` for `x5t#S256`, which RFC 7515 defines as base64url,
    so a correct thumbprint containing `-` or `_` fails a validator that asserts
    the keyword. The test reads `base64` as either alphabet, which still rejects a
    string that is neither, and asserts the defect.
  - **The schema is weaker than DSS.** It accepts a header with `x5c` alone, which
    is clause 5.1.7's "at least one of", and DSS reports that as not baseline. The
    test asserts the gap, and the claim does not cover that form.

  The files carry their source, tag and SHA-256 in a `NOTICE.md`, are pinned
  `-text`, and a test checks the bytes. Everything passed on the first run apart
  from the encoding point, so the module did not change.

  The register row reads `Yes`, with its class, scope and deviations and the
  statement that it is self-declared. The comments that called the DSS oracle the
  one check that is not circular now name both. Not run: ETSI's own Signature
  Conformance Checker, which is an account-based web service with no API, so it
  cannot run in CI. The oracle still pins DSS 6.2.

- **IDTA's own AAS test tooling now checks every committed Environment, and the
  register's IDTA row makes a claim.** `aas-test-engines`, which IDTA's
  `admin-shell-io` organisation publishes as the official test tooling for the
  Asset Administration Shell, runs in `aas-oracle.yml` beside `aas-core3.0`. The
  two share no code and no author. Both pass all thirteen Environments (twelve
  product groups and one scenario), and the new script fails unless an
  Environment exists for every product group, read from the schema directories.
  - **The claim is made against IDTA-01001-3-0, not 3-2**, and the register row
    says why. The tool lists AAS 3.0 and no other revision, and its file check
    ignores the version it is given. aas-core-works publishes Python packages for
    3.0 and 3.1 and none for 3.2. A 3-2 claim would have no independent check of
    its constraints, which include two new ones. The script fails the day the
    tool lists a second revision, so the pin cannot move past that point unread.
  - **3-2 adds a `Batch` value to `AssetKind`**, for digital product passports.
    `dpp-aas` still emits `Instance` for a batch-level passport, which every
    revision accepts. Whether to emit `Batch` is a mapping decision, and IDTA's
    change log marks the addition as not backward compatible.
  - The tool does not implement `AASd-021` and `AASd-077`; its source says so.
    `aas-core3.0` verifies both, and the register row lists the gap.
  - The script rejects a duplicated `idShort` and a member the class does not
    define before it looks at a real Environment, so a tool upgrade that stopped
    checking would not leave the job green.

  The two tools and everything they install are hash-locked in
  `.github/oracle/aas/requirements.txt`; the workflow had pinned only
  `aas-core3.0`. The oracle job keeps its name, since the repository's ruleset
  requires it by name.

- **An independent JSON-LD processor now expands everything this workspace
  emits, and the register's JSON-LD row makes a claim.** The context tests held
  the contexts to this repository's own reading of JSON-LD, and said that the
  workspace ran no processor. `jsonld-oracle.yml` now builds a corpus with the
  real builders (a DID document at a first key and after a rotation, the passport
  credential, the access credential with and without a status entry, and a framed
  passport of each of the twelve product groups, plus the five contexts they
  carry) and expands all of it with PyLD 3.3.0, in JSON-LD 1.1 mode.
  - It fails on a processor error, and on any property that expands to nothing.
    The processor reports each dropped property, and the same set is recomputed
    from an expand-and-compact round trip so each is named by path.
  - The processor is given the three W3C contexts the documents reference
    (`credentials/v2`, `did/v1`, `cid/v1`), vendored with their SHA-256, and no
    other. A context added to a builder fails the oracle by name until somebody
    vendors it.
  - It fails on a node identifier that is a relative IRI. PyLD is passed an
    explicit null base for that: when the option is left out, it resolves a
    relative IRI against `http://example.org/base/` of its own accord, which is
    how the passport's identifier, below, went unseen until a second processor
    (jsonld.js) was run over the same corpus.
  - It fails if one of our contexts can no longer be layered after
    `credentials/v2` or `did/v1`, which both protect `id` as `@id`.
  - Planted defects were each caught: a key with no term, a term mapped to
    nothing or to a relative IRI, the scoped `productIdentifier` context removed
    (which drops `gtin` and `scheme`), and an edited vendored context.
  - **One gap is listed, not hidden.** A framed passport's context defines a term
    for each key of the envelope and for the product identifier, and for nothing
    beneath them. A processor therefore drops the keys inside `manufacturer`,
    `materials` and the other envelope objects, and every key of
    `productGroupData` except the identifier: 191 key paths across the corpus.
    The documents are still conforming JSON-LD, and they still carry the
    envelope's meaning, but a consumer reading the `ld+json` form gets no linked
    data below it. The oracle allows exactly that gap, fails on any other drop,
    and fails when the gap closes so the allowance is deleted. Whether to give
    those keys terms is a vocabulary decision this change does not make.

- **GS1 Digital Link URI Syntax 1.7.0 is the revision this crate is read against,
  and the register's GS1 row makes a claim.** The revision had never been
  established: an earlier "v1.2" had no source, and the parser had been diffed
  against nothing. Section 4's grammar was read in full and every rule compared,
  and `gs1_syntax_rules_corpus.rs` now holds one URI for each: the value format of
  each of the sixteen primary keys and of each qualifier, the qualifier sequences
  and the four composite paths, the scheme and host, the percent escapes, and the
  extension parameters of the query.
  - **GS1's own engine judges the corpus, and does parse whole URIs.** The issue
    left that open. The Barcode Syntax Engine, a component of the Barcode Syntax
    Resource that section 2 of the standard names, takes any `http` or `https`
    input as a Digital Link and validates it, so no second oracle was needed.
  - Each case carries the grammar's verdict, and a reason wherever this reader or
    GS1's engine departs from it. Both tools are pinned to the grammar except where a
    reason says so, and a reason that stops being true fails the oracle, so
    neither list of departures can go stale. Planted regressions were caught: a
    check digit left unchecked, the 415 rule removed, a dropped or an invented
    reason, and a flipped grammar verdict.
  - **GS1's engine is not always the evidence.** It is lenient about a second
    primary key in a path, a malformed percent escape, a raw sub-delimiter, a
    port's digits, a fragment and the shape of the query, and it refuses an empty
    host, a raw double quote, and the sub-delimiters and escapes the grammar's
    `reg-name` allows in a host. For those the register says the verdict rests on
    this repository's reading of the grammar.
  - **A Global Model Number's check character pair is verified**, by the GS1
    General Specifications' calculation for alphanumeric keys, wherever the
    dictionary names `csumalpha`. GS1's engine runs the same calculation; its own
    test vectors, which between them weigh every symbol of CSET 82, are unit
    tests here, and the corpus holds the two implementations to each other.
  - **A value that cannot begin with a GS1 Company Prefix is refused** where the
    dictionary names `gcppos1` or `gcppos2`: it wants the four digits the shortest
    prefix has, at the first or second character. That is the check GS1's linter
    makes unless it is given GS1's allocation data.
  - Not done: the query string is still not read, so a malformed data attribute is
    accepted, and whether a GS1 Company Prefix is one GS1 has allocated is not
    checked, which needs GS1's allocation data. Both are listed as deviations. EN 18219 clause 6.3.2 names 1.6.0, and whether a
    1.7.0 claim carries over to it is left to the harmonised-standard assessment.

- **The RFCs' own test vectors now run in `just check`.** The signature library,
  the canonicaliser and the key-derivation function had been checked only
  against this repository's own expectations, which cannot catch a misreading
  shared by the code and its tests. Five RFCs publish vectors for things this
  workspace relies on, and all five now run:
  - RFC 8785: Appendix B's 24 number serialisations, the worked example of
    clauses 3.2.2 to 3.2.4 compared byte for byte, and the data for the UTF-16
    property sort. Every signature and content hash in the workspace is over
    this canonical form.
  - RFC 8032: the five Ed25519 vectors of clause 7.1, including the 1023-byte
    message, through `ed25519-dalek`.
  - RFC 8037: appendix A's Ed25519 key pair and public JWK, through the
    `publicKeyJwk` this crate emits and the DID-document key reader, and the JWS
    of A.4 and A.5, which this crate's verifier accepts.
  - RFC 9106: clause 5.3's Argon2id vector, through the `argon2` crate the
    keystore uses. The keystore's cost parameters are not the RFC's, so the
    vector runs through the crate with the RFC's parameters.
  - RFC 9562: appendix A.6's UUIDv7 example, through the carrier-serial
    derivation, which relies on the layout the RFC defines.

  All of them passed, so nothing else in the workspace changed. RFC 8037's A.3,
  the JWK thumbprint, runs with the thumbprint code under Breaking above. Not
  run: the NaN and Infinity rows of RFC 8785, which a `serde_json::Value`
  cannot hold; and the larger number file and the input and output files that
  the RFC's author publishes separately.

- **The shipped schemas are checked against Draft-07 itself, and the register
  makes its first conformance claim.** Every product group schema declares
  Draft-07, but `schema_conformity.rs` showed only that each one compiles in the
  library that enforces it. That is circular: a schema the library tolerates and
  Draft-07 forbids would have passed. Two checks now run in `just check`:
  - every embedded schema, of every version, is validated against the Draft-07
    meta-schema, vendored verbatim from json-schema.org. The check is shown to
    reject a bad `type`, `required`, `minimum`, `minLength`, `enum`, `pattern`
    and `additionalProperties`, at any depth;
  - the official JSON-Schema-Test-Suite files for the keywords and formats the
    schemas use (22 files and 710 cases, with `date`, `date-time` and `uri`
    asserted) run against the pinned `jsonschema` crate as a Draft-07 validator,
    and the registry's `validator_for` is checked to resolve to Draft-07 for every
    schema. Every case passes and none is excluded.

  The meta-schema has one blind spot, which the tests assert rather than
  describe: Draft-07 permits unknown keywords, so a misspelt `minLenght` is a
  valid schema that constrains nothing. A census of the keywords the schemas use
  closes it. It fails on any keyword that is not a Draft-07 one, and on any used
  keyword or format whose suite file is not vendored, naming the file to take.

  The vendored files carry their source, commit and SHA-256 in a `NOTICE.md`, are
  pinned `-text`, and a test checks the bytes, so a suite file cannot be edited
  until it passes. Everything passed on the first run, so no schema changed.

  The JSON Schema row of the register now reads `Yes`, with its class, scope and
  known deviations, and the statement that it is self-declared. It is the first
  claim in the register. Not run: the keywords no schema uses, such as
  `patternProperties` and `if`/`then`/`else`; and remote `$ref` retrieval, which
  the workspace builds the library without. A test checks that no schema has a
  `$ref` that leaves its document.

- **The W3C's DID test suite now runs over the DID documents we produce.**
  `build_did_document` had been checked only by tests written by the people who
  wrote it. A new workflow, `did-oracle.yml`, builds five documents with it: a
  first key, a hygiene rotation, a compromise, both of those in one history, and
  a host with a port. It then runs the suite's `did-core-properties` and
  `did-production` suites over them, 185 assertions, all passing. The suite is
  Node, so it has its own workflow and the workspace build still needs none. It
  is pinned to a commit of `w3c/did-test-suite`, which publishes no releases, and
  installed from its own lockfile.

  The same job runs those documents again with two rules broken on purpose, and
  fails unless the suite goes red. A matcher that had stopped checking anything
  would otherwise leave the job green.

  The documents are given to the suite as the JSON-LD representation, which is
  what they are: each carries `@context`. The register's DID row now claims a
  conforming DID document, with the scope and the rules the suite does not reach.
  Not claimed: the plain JSON representation, which this library does not
  produce; DID syntax, resolution and consumption; and the `did:web` method,
  whose specification is not a W3C standard.

- **SD-JWT array elements (RFC 9901 clause 4.2.2) are now read and written.**
  An issuer can hide one element of an array and leave the rest, and the verifier
  had no way to take that back. A placeholder `{"...": "<digest>"}` with a
  Disclosure becomes the value it hid, in its position, and is read in turn for
  placeholders and `_sd` arrays of its own. A placeholder with no Disclosure is
  removed, as clause 7.1 step 3.d says; before, it reached the caller as an object
  where a string was expected.
  - **Verifier.** A digest may not appear twice in the token, whichever way it is
    embedded. A Disclosure of the wrong kind for the digest that matched it is
    refused (steps 3.c.ii.1 and 3.c.iii.1), an object of one key `...` holding a
    string is a placeholder and any other object is left as an object, and an
    element Disclosure no digest refers to refuses the token, as any other does.
  - **Holder.** `present` selects by digest and needed no change.
  - **Issuer.** `Disclosure::element` and `conceal_elements` hide chosen elements
    in place, one salt each, and sort nothing, since the order of an array is its
    data. They add no decoys and do not descend, and the register says the
    payload around the digests is checked by this repository's tests alone.
  - **Evidence.** The RFC's own cases now run: the worked example of clauses 4.2.2
    and 4.2.4.2 with both outputs it states, section 5.1's issuance of two
    nationalities, section 5.2's presentation of one with the Processed payload
    the RFC prints, and Appendix A.2, where the disclosed element holds digests of
    its own. They passed on the first run. Six planted breakages (a kept
    placeholder, a revealed element not read in turn, no kind check, no repeat
    check on placeholders, a revealed element not counted as used, a placeholder
    with a second key) are each caught. A property test holds the whole round trip
    to a model of which elements should remain.
  - **Not done.** Nothing in `dpp-vc` issues array-element Disclosures: the access
    policy classes fields, and says nothing of one element of an array. That is a
    decision for whatever consumes this, not for this crate.

- **The standards register makes its first three conformance claims: RFC 9901,
  RFC 8785 and RFC 8032.** Each is a `Yes` with its class, scope, known
  deviations, the statement that it is self-declared, and the paths of its
  evidence, which the claim-form check in `standard_citations.rs` now holds them
  to. The evidence in each case is the RFC's own test data, run on every build.
  - **RFC 9901** was the thin one. Its vectors covered a Disclosure and its
    digest and nothing else, which would have carried a claim for the Disclosure
    only. The RFC's own complete examples now run through `SdJwt::parse` and
    `disclosed_payload`: Appendix A.1, A.3 and A.4, with decoy digests, recursive
    Disclosures and a Key Binding JWT, each processed to the payload the RFC
    prints; sections 6.1 to 6.3, three structures of one claim, with every digest
    the RFC prints; and a Holder's presentation rebuilt from A.3's issued token to
    the RFC's. They passed without a change to the module. Two planted breakages
    (nested Disclosures not opened, no Disclosure applied) each fail most of them.
  - **The claim is narrower than the RFC.** It covers Disclosures for object
    properties and for array elements with SHA-256, with no Key Binding and no
    decoys issued, and it says so. The RFC's own signatures are ES256, which this
    crate does not implement, so no signature is checked against them; the module
    never verified the Issuer-signed JWT, and the row says that is the caller's.
  - **RFC 8785**: the number table already ran from IEEE 754 bit patterns, and
    now also from text, because a passport reaches the canonicaliser as JSON text
    where an integer is not a double. An integer a double cannot hold is rounded
    to the nearest one, which the table's rows for 2^53 pin. The row lists three
    deviations: `-0` is written as `0` and not refused, which a verified erratum
    (7920) says a parser should do; a repeated member name is resolved by
    `serde_json` before the canonicaliser sees it; and an integer beyond ±2^53,
    which clause 3.1 keeps out of the input by requiring every number to be a
    double, is written as the nearest double without a warning and not refused.
  - **RFC 8032**: the five vectors of clause 7.1 are the evidence, run on the
    `ed25519-dalek` version locked in `Cargo.lock`, since nothing here
    implements the curve. Verification is `verify_strict`, which refuses a small-
    order key or nonce and compares the cofactorless equation, so it accepts a
    subset of what the RFC permits. The row says so.

  The RFC Editor's errata for 8785 and 8032 were read, and none changes a vector.
  Three more rows have vectors that run (RFC 8037, RFC 9106, RFC 9562) and are not
  claimed here. RFC 9106's vector runs through the argon2 library with the RFC's
  parameters and not through the keystore's own, so it would not support a claim
  about the keystore.

- **SD-JWT Key Binding (RFC 9901 clauses 4.1.2, 4.3 and 7.3).** An Issuer
  names the Holder's Ed25519 key in `cnf` with `sd_jwt::holder_key_confirmation`,
  RFC 7800's `jwk` confirmation method. A Holder binds a presentation with
  `SdJwt::present_with_key_binding`, which signs a Key Binding JWT (`typ:
  kb+jwt`, `iat`, `aud`, `nonce` and the `sd_hash` of what is presented, which
  `SdJwt::sd_hash` computes) with the key `cnf` names and no other. A Verifier
  whose policy requires Key Binding reads with
  `SdJwt::disclosed_payload_with_key_binding` and a `KeyBindingPolicy`, the
  nonce, audience and an instant it supplies: a token without one is refused,
  and each check of clause 7.3 step 5 that fails is named in
  `SdJwtError::KeyBindingRejected`. Which of the two reads a Verifier calls is
  its policy, never the token's shape. Both independent implementations judge
  thirty-one bound presentations with Key Binding required, the Kotlin library
  with its own default Key Binding verifier, and this crate validates the Key
  Binding JWTs they issue; the RFC's own three, made with P-256 Holder keys, are
  checked by their `sd_hash`. (#428, #431)

- **SD-JWT VC Key Binding.** A credential bound to its Holder carries the
  Holder's Ed25519 key as `cnf`, signed in the clear, which the profile's clause
  2.2.2.3 requires for Key Binding. A Holder binds a presentation with
  `SdJwt::present_with_key_binding`, and `sd_jwt_vc::verify` with a
  `KeyBindingPolicy` checks it as RFC 9901 clause 7.3 and the profile's clause
  2.4 say, with the key in `cnf`. Only the `jwk` confirmation method is read, so
  no key material is fetched (the profile's clause 8.3). Both independent
  implementations read a bound credential for every product group with Key
  Binding required, to the passport plus `cnf`. The TypeScript library issues
  five bound credentials and the Kotlin library four, and `verify` reaches each
  library's verdict under the same challenge, including the refusal of one made
  for another audience. Handed a bound token, a reader that asks for no Key
  Binding refuses it, as the Kotlin library does in the same mode. The
  TypeScript library reads clause 7.3 step 3 instead and accepts it, which its
  judge lists. Still no conformance claim for the profile, which is an
  Internet-Draft. RFC 7800, whose `jwk` method names the Holder's key, gets a
  row in the standards register. (#430)

- **An independent implementation of RFC 9901 now judges the SD-JWTs this
  repository issues, and issues some for it to read.** `sdjwt-oracle.yml` runs
  `@sd-jwt/core` 0.22.0, pinned by a committed lockfile and installed with
  `npm ci --ignore-scripts`, in four ways. It reads the claim trees this crate
  issues, each presented every way a small tree allows and in a sample of the ways
  a large one does, and must arrive at the claims a verifier is meant to see,
  which the corpus works out without this crate's code. It judges fifty-one tokens
  each broken in one clause and re-signed, and must reach this crate's verdict,
  and its claims where both accept; three differences are listed in the script
  with the clause and the side the RFC supports, and a listed difference that has
  stopped being one fails the run. Agreement is not enough on its own: the
  thirty-seven of those tokens that break a rule no reader may let through must be
  refused by this crate's processing alone, whatever the libraries say, so a
  misreading shared by all three still fails. The hiding of claim order (clause 4.2.4.1) is
  judged in the one way it can be, since the original order cannot be seen but
  whether an `_sd` array is sorted can: every such array in the tokens this crate
  issues, and in the RFC's own, must be strictly ascending, which makes its order
  a function of the salted digests alone. It verifies the RFC's own seven vendored tokens against their ES256
  signatures with the key of Appendix A.5, and the `sd_hash` of the three Key
  Binding JWTs, which covers every byte of a presentation. And it issues more than
  two hundred tokens, reproducibly from fixed seeds, that this crate reads back to
  the claims the library verified. A credential per product group, issued by
  `dpp_vc::sd_jwt_vc::issue` from the group's schema fixture, is judged the same
  way, with each `kid` recomputed from the signing key as its RFC 7638 thumbprint
  in RFC 9278 form, and credentials the library issues are verified by
  `dpp_vc::sd_jwt_vc::verify`. The judges refuse a token with a changed signature,
  a stranger's key and a changed Disclosure before they judge anything, and report
  every failure rather than the first. The signature itself is checked by Node's
  `crypto`, not by the library, which calls back for it; and the credentials are
  judged at the level of the RFC only, since the credential profile is an
  Internet-Draft.

  A second implementation of a different lineage, the EU wallet's Kotlin library
  `eudi-lib-jvm-sdjwt-kt` 0.20.2, runs in the same workflow, pinned by version and
  by the checksum of each of its 25 jars, and judges even when the first judge has
  failed, since a disagreement is when its verdict is wanted. It judges the same
  corpus and credentials, verifies the RFC's seven tokens and reads them to the
  claims this crate reads, and signs and verifies Ed25519 with its own default,
  Nimbus JOSE on Tink, and it issues 195 tokens for this crate to read. It differs from this
  crate in seven places, each listed in its source with the clause and none a
  defect here. Three, a number as the salt of either kind of Disclosure or as a
  claim name, are the library's leniency against clause 7.1 steps 3.c.ii.1 and
  3.c.iii.1, which refuse a Disclosure that is not the array clause 4.2.1 or 4.2.2
  defines, and are reported to its maintainers. Its issuer shuffles
  `_sd` rather than sorting it, which is why the sortedness check is a claim about
  this crate's issuer only. The register row for RFC 9901 says what this shows and
  what stays unclaimed, and RFC 8259, which the corpus cites for two edge cases,
  gets a row of its own. (#420, #426, #427)

- **The CI this repository described, and relied on, now exists.**
  `VERSIONING.md` said CI ran `cargo-semver-checks`, and `.gitignore` said testing
  against the newest dependencies "moves to the scheduled advisory run". No
  workflow did either, and six more gaps sat beside them. They are closed
  together:
  - `semver.yml` prints, on each pull request, what the change breaks in the
    public API against the branch it merges into. It reports and never fails:
    below 1.0 a minor release may break, and the tool does not see a changed
    parameter type. `just semver` stays the release-time check against the last
    published release.
  - `newest-deps.yml` runs weekly: it resolves the workspace and `plugins/` to the
    newest releases the pinned compiler accepts, runs the tests, commits nothing,
    and attaches the lockfiles when it fails. A release that needs a newer
    compiler is listed in the job summary and is not a test failure.
  - `just audit`, the `Security audit` job and the daily advisory run read only
    the root lockfile. They now cover the root, `plugins/` and `fuzz/`, with
    `cargo audit -f` and `cargo deny --manifest-path`, and each scans all three
    before it fails. `cargo audit` found nothing in the other two. `cargo deny`
    failed on both: the eleven plugins and the fuzz crate depend on workspace
    crates by path without a version, which `deny.toml` refused outright, and
    `libfuzzer-sys` is `(MIT OR Apache-2.0) AND NCSA`. The plugins are now
    `publish = false`, which is what they are, `allow-wildcard-paths` applies to
    private crates only (a published crate is still refused one, shown by
    removing a version from `dpp-crypto`), and NCSA is allowed for
    `libfuzzer-sys` alone.
  - `just lock-regen` brings the three lockfiles back in line with their
    manifests, and `lock-check` and CI's lockfile step name it when they fail.
    It moves only what a changed requirement forces: re-locking `fuzz/` after a
    `serde_json` bump moved `serde_json` and nothing else.
  - `workflow-lint.yml` runs zizmor and actionlint over the workflows on every
    pull request, on `main` and weekly, both downloaded at a pinned version and
    checked against a recorded SHA-256. zizmor reported fifteen checkouts that
    kept the job token (all now set `persist-credentials: false`), a pin of
    every `dtolnay/rust-toolchain` and `taiki-e/install-action` use to a commit
    with no history in the repository it names (below), five Dependabot entries
    with no cooldown, and an unlocked `npm install` of a package with no
    dependencies, which is accepted in the workflow with the reason. Every
    pinned action's comment now names the exact release its commit is
    (`# v7.0.1`, not `# v7`): zizmor checks the comment against the tag, so a
    major tag moved upstream failed the lint on code that had not changed, as
    `actions/setup-java` did by moving `v6` to v6.1.0 between two runs.
  - `dependabot.yml` now watches `fuzz/`, the GS1 and SD-JWT npm pins, the DSS
    Maven pin, and the AAS and JSON-LD pip pins, and every entry waits a week
    after a release. The pip entries are unproven, because both files are
    `uv pip compile` output; the file says what to do if the first run shows they
    do not work. The Kotlin library's pin, the DID test suite's commit and the
    two lint tools stay manual, each with its reason.
  - `standards-status.yml` (`just standards-status`) compares the IETF rows of
    the standards register with the RFC Editor's index every week: the status,
    every RFC that updates or obsoletes the specification, and whether a draft has
    since been published as an RFC. It never edits the register. All 22 rows
    matched on its first run, and five errors planted in a copy of the register
    were each reported.
  - `mutants.yml` runs `cargo-mutants` monthly on `dpp-crypto` and `dpp-rules`,
    in four shards each, and lists every surviving mutant on one page. It reports
    and never fails.

  Which oracles are required checks was settled by the ruleset change that
  followed the conformance claims. The two WASM build workflows are still
  path-filtered, so they cannot be required. (#412)

- **The routes the registry's own interface uses to read a submission back.**
  Read from its web client on 2026-10-14 and `Observed` in `ENDPOINT_BASIS`: a
  submission's outcome is a task on a separate dashboard service,
  `RegistryEndpoint::dashboard_base_url`, listed at `TASKS_PATH` (paged; a
  registration is a `DPP_REGISTRATION` task carrying a `taskId`, the
  `correlationId` and a `status`) and read at `TASK_RESULT_PATH_TEMPLATE`, keyed
  by the task identifier. `PRODUCT_GROUPS_PATH` lists the registry's product
  groups. No route that takes a correlation identifier was seen, and the
  registration POST's response is not read by the client, so how a caller gets
  from one to its task is unobserved. `STATUS_PATH_TEMPLATE` and
  `TRANSFER_PATH_TEMPLATE` now say that their `{id}` is the registration
  identifier, never a caller's own passport identifier, which the registry has
  no record of. (#98)

- **The registry's product-group codes.** A registration names its group by
  the registry's code, and `registry_product_group` gives it for this
  workspace's group: `PRODUCT_GROUP_BATTERIES` (`"BATTERIES"`, observed as the
  group the registration screen preselects). No other group's code has been
  seen, and none is invented: the answer for every other group is `None`.
  `RegistrationPayload::check_coherence` compares the product group in the
  registry's code where there is one. (#98)

- **`RegistrationPayload::check_coherence` checks a registration against the
  passport it registers.** IR (EU) 2026/1778 Art. 8(7) has the registry read
  the passport on submission and confirm that the registration data cohere
  with it (point (b)) and that it conforms to the level registered (point (c)).
  The check compares the carrier URL, the product identifier, the product
  group, the level, the model and batch identifiers, the commodity code and the
  operator and facility identifiers, and requires the model and batch links
  Art. 8(4) and 8(5) make where the passport shows they exist. A value the
  passport does not state is not compared, since the registry cannot
  contradict what it cannot read: a public view withholds the batch unless the
  product group opens it. Which data are mandatory for the registry is for
  delegated acts and templates no product group has yet, so this is a reading
  of point (b) over the fields this crate registers. Refusals are
  `RegistryValidationError::Incoherent`. (#98)

- **`TOKEN_PATH`, with its basis.** The token URL every `RegistryEndpoint`
  builds is now a declared route, `Assumed` in `ENDPOINT_BASIS` like the others:
  Art. 2(3) makes a token part of the access model, and nothing published says
  where one comes from. (#98)

### Changed

- **A calculation receipt's hashes come from the workspace's one content
  hasher.** `dpp-calc`'s `jcs_hash` computed SHA-256 over JCS bytes itself,
  beside `dpp_rules::canonical::content_hash`, whose docs say no integrity-hash
  consumer re-implements it. It now calls that function, and the digests are
  unchanged. To make that possible, `content_hash` takes any `Serialize`, not
  only a `serde_json::Value`. A caller holding a `&Value` compiles as before. A
  caller that converted a typed value with `serde_json::to_value` first can now
  pass it directly, and should: that conversion turns a non-finite float into
  `null` and hashes it, where the typed value is refused. (#473)

### Fixed

- **Two ruleset resolvers gave a different reason than the third for the same
  situation.** `resolve_recycled_content` reported a ruleset awaiting an act, or
  one that had ended, as `OutOfScope`. `resolve_repairability_index` reported
  an ended ruleset as `NotYetInForce`, with a start date already past. All three
  now share one function, so each gives the reason `resolve_repairability`
  always gave: a known future date first, then a pending act, then an expiry.
  No ruleset in this build reached either case, so no answer changes. (#476)

- **Four shipped strings carried a run of spaces mid-sentence.** Each had lost
  the `\` of a line continuation but kept the indentation after it:
  - the battery plugin's `reporting_year_missing` finding;
  - `dpp_rules::batteries::recycled_content::ART8_DECLARATION_EMPOWERMENT`, which
    callers receive in `Art8DeclarationDuty::Undetermined`;
  - the message of `JadesError::EmptyCertificateChain`;
  - a panic message in `dpp-vc`'s JSON-LD context.

  Five test assertion messages had it too, two of them with the backslash turned
  into a `\n`. New `string_literals.rs` in `dpp-tests` fails on any string
  literal with four or more spaces between words on one line, unless the
  literal writes its own `\n`. Two doc comments in `dpp-digital-link`'s syntax
  dictionary also named a test that does not exist and said the URI parser
  accepts only AI `01`. (#475)

- **The TypeScript SD-JWT oracle's array cases hid nothing.** `@sd-jwt/core`
  conceals an array element only when `_sd` names its index as a number. A string
  index is ignored, and the library issues a valid token with no Disclosure for it.
  `issue.mjs` wrote its indices as strings, so 11 of its 13 array cases, its
  credential case for an array element, and every array element in its 120 random
  trees hid nothing, and passed because the library reads back whatever it issued.
  The independent evidence for array elements (RFC 9901 clause 4.2.2) was the
  Kotlin issuer's and the RFC's own examples. The indices are now numbers, which
  puts 495 array-element Disclosures, in 126 tokens, in front of this crate where
  there were none. Every case also checks that the library issued as many
  Disclosures as its frame asks for, so a frame it ignores fails the run.

- **An independent implementation found four ways this crate read a malformed
  SD-JWT as a good one.** Its own tests could not, having been written from the
  same reading of RFC 9901 as the code.
  - **A last Disclosure that lost its closing `~` was taken for a Key Binding
    JWT.** `JWT~D1~D2` parsed as one Disclosure and a Key Binding JWT, so the
    claim in `D2` was missing from the result and nothing said so. The last
    segment must now be a compact JWS (clause 4).
  - **`_sd_alg` was stripped at every depth.** Clause 4.1.1 forbids it below the
    top level and step 3.f removes it from the top level only, so a nested one
    deleted a claim of that name without a word. It is refused.
  - **An `_sd` array with a number in it was read for its strings.** Step 3.b.i
    reads only an `_sd` that refers to an array of strings, so the digests beside
    the number were treated as embedded and their Disclosures revealed, where the
    RFC reads the array as carrying none and refuses the token for the Disclosures
    left unreferenced (step 5).
  - **A Disclosure named `_sd_alg` was accepted.** Clause 4.2.1 forbids a name that
    already exists as a permanently disclosed claim, which at the top level is
    `_sd_alg` once the hash is stated (step 3.c.ii.3 refuses the collision);
    clause 4.1.1 forbids it below the top level; and where it is absent, step 3.f
    would strip it once revealed. This crate stripped `_sd_alg` before it
    substituted Disclosures, so none of the three could fire and the claim came
    back as an ordinary one. The name is now reserved with `_sd` and `...`.

- **A framed passport had no name in linked data.** The context aliases `id`
  to `@id`, and a passport's `id` is a bare UUID, which is a relative IRI
  reference. Converting a framed passport to RDF with no base IRI dropped every
  statement about the passport itself (jsonld.js reports a "relative @id
  reference"), and a processor that supplies a base named the passport after
  wherever that was. The passport's credential names it `urn:uuid:` and its id,
  so even with a base the two were unrelated nodes. `frame_passport` now writes
  `id` in that form, from the new `dpp_vc::passport_iri`, which the credential's
  subject uses too, and `strip_context` turns it back. With it, PyLD and
  jsonld.js give the same canonical RDF for every document in the oracle's
  corpus.

- **A JSON-LD processor refused every access credential, and one of its
  subject's keys had no term.** The credential's inline context redefined `name`,
  which the base context (`credentials/v2`) protects as `https://schema.org/name`,
  and a conforming processor fails the whole document when a protected term is
  redefined. The subject also serialises `productGroups`, while the term was
  spelled `product_groups`, so the key was dropped on expansion with no error.
  The redefinition is gone, so `name` is schema.org's, and the term is now
  `productGroups`, in the camelCase spelling the other terms use. Both were found
  by running a processor over the credentials; nothing in this workspace had.
  The credential's `@context` array is unchanged in shape, and `dpp:productGroups`
  replaces `dpp:product_groups` as the IRI.

- **A primary key's value was written into a Digital Link unescaped.** A CPID may
  hold `#` and `/`, so `AB-C#/` was built as a fragment and a new path segment, and
  the link no longer meant the key it was built from. `DigitalLink::build` now
  escapes the primary key as it does a qualifier. The round-trip check over the new
  corpus found it.

- **Processing an SD-JWT payload is now bounded in depth.** `disclosed_payload`
  recursed once per level of the processed payload and nothing limited how deep
  that went. `serde_json` limits each Disclosure it parses, but each Disclosure is
  parsed on its own, so Disclosures nested inside one another could go deeper than
  it allows in a single document. Processing now refuses a value deeper than 127
  levels, the deepest a value sits in a document `serde_json` parses, with
  `SdJwtError::TooDeep`, so no payload `serde_json` would parse on its own is
  refused; a test pins both sides of that line. The recursion predates array
  elements, which add a second path into it.

- **The Critical Raw Materials Act's Art. 28(2) deadline was recorded a year
  late.** The Official Journal text printed 24 November 2026 in Arts. 27(6),
  27(7)(a), 28(2), 31(2), 44(1) and 47. Corrigendum 2024/90330 (3.6.2024) makes it
  24 November 2025, and moves Arts. 48(1) and 49(2) from 24 May 2028 to 2029. The
  0.21.0 entry for this Act, and the inventory reason it describes, carry the
  uncorrected year. That is history and is left alone; this is the correction.
  Corrigendum 2024/90589 corrects Art. 30(4) and the Art. 4(5) list in Art. 43,
  and touches nothing recorded here. A corrigendum-only consolidation is
  `Consolidated` in this catalog's own terms, which the instrument now says: the
  Official Journal text of 3 May 2024 is not the one to cite. (#314)

- **Battery schemas v2.6.0 and v2.7.0 say the CRM Act "does not govern
  disclosure".** Both shipped in 0.21.0, and v2.8.0 repeated it. As a statement
  about the Act it is false: Art. 28 governs disclosure of magnet information for
  a closed list of products. Scoped to batteries it is true, since batteries are
  not on that list, but the sentence did not say so. A published schema version is
  never edited, so v2.6.0 and v2.7.0 keep the wording and this entry is the
  erratum. v2.8.0, new in this release, says that Annex II of the Act lists
  the critical raw materials and that the field's disclosure rests on the
  Batteries Regulation alone. (#314)

- **Six `CITED_NOT_MODELLED` reasons had never been read; all now have been.**
  Each is rewritten to claim only what the held text shows, and marked `Sourced`.
  "Not a passport instrument" was checked by searching each text for the word,
  which none of the six contains. What the reading changed: (#318)
  - **RoHS**: Annex II lists ten substances, not the six of the 2011 text; the
    four phthalates came in with Delegated Directive (EU) 2015/863.
  - **Toy Safety Directive**: not "superseded". It is repealed with effect from 1
    August 2030 (Regulation (EU) 2025/2509 Art. 56), and Art. 57 lets toys placed
    before then stay on the market.
  - **Company law directive**: Art. 16(1) requires the European unique
    identifier and sets its minimum content. Its form is in Implementing
    Regulation (EU) 2015/884, so "establishes" was loose.
  - **Tyre labelling**: also carries a product-database duty (Art. 5, Annex VII,
    with Art. 5(7) keeping the data five years). The reason also predicted where a
    future tyre passport would come from, which the Regulation cannot show.
  - **Energy labelling for smartphones and tablets**: also carries a
    product-database duty (Art. 3(1)), and defines the repairability class and
    index the electronics schema's repairability inputs feed (Annex II point C,
    Annex IV point 5).
  - **REACH**: Art. 33 and Annex XVII entry 72 hold in the 22 June 2026
    consolidation. Appendix 12 is a long list that includes phthalates and
    several solvents and dyes.
  - Nothing in the inventory is `Assumed` now, so the rule that a `Sourced`
    reason must name an article or annex is run against entries made for the
    purpose, which the real ones can no longer show.

- **The Wasm plugins carry the workspace version.** `plugins/Cargo.toml` is a
  separate workspace, so cargo never moved its version: it sat at 0.2.0 from
  0.11.0 to 0.20.0 while the artifacts changed, and was set to 0.3.0 by hand.
  Anything that caches, pins or reports a plugin by version was describing
  several releases' worth of different artifacts with one string. It now moves
  in lockstep with the workspace's, and a test fails when the two differ. (#354)
  - **Why not "bump it when a plugin changes".** Every plugin compiles
    `dpp-plugin-sdk`, `dpp-plugin-traits` and `dpp-rules`, none of which is under
    `plugins/`. Across the eleven releases from 0.11.0 to 0.21.0, `plugins/`
    changed in four and that closure in seven, so a tripwire on `plugins/` alone
    would have missed three. The price of lockstep is a plugin version that moves
    in a release where no plugin changed; nothing reads it to decide anything.
  - `docs/governance/RELEASE.md` said plugin versions "track independently" and
    that the artifacts are attached to GitHub Releases. Nothing did either, and
    no workflow in this repository attaches them. It now says what is true.

- **`cargo release` moves the plugins' version.** The lockstep test only fails
  when the plugins' version differs from the workspace's; nothing moved it,
  because `plugins/` is a separate workspace that cargo-release never sees. A
  release would have bumped the workspace, left the plugins behind, and turned
  the next push red. `crates/dpp-tests/Cargo.toml` now carries a
  `pre-release-replacements` entry that sets `plugins/Cargo.toml`'s version to
  the one being released, and a `pre-release-hook`, `just relock`, that
  re-resolves the lockfiles of `plugins/` and `fuzz/`. `fuzz/Cargo.lock` is in
  the hook for the same reason: it records the workspace crates' versions too,
  and a release without the hook left it failing `just lock-check`. The hook
  does nothing under `--dry-run`, where cargo-release runs hooks as well. (#423)

- **A JWS whose protected header carries `crit` was accepted.** RFC 7515 clause
  4.1.11 says a recipient must reject a JWS whose `crit` lists an extension it
  does not understand, and `dpp_crypto::jws` never read the member. A token its
  producer had marked "do not process this unless you understand the extension"
  therefore verified whenever its signature did. `verify_jws` and
  `jws::signer::verify` now refuse any `crit`, since this crate understands no
  extension, and so does every verifier built on them: the snapshot bound, the
  access credential, the local identity service, SD-JWT VC verification, and a
  ruleset bundle checked through an adapter over `verify_jws`. Nothing this
  workspace signs carries `crit`, so no existing token is affected.

- **Three measured values of one battery were labelled public.** In battery
  schemas v2.6.0 and v2.7.0, `dynamicPerformance` is `individual` (Annex XIII
  point 4(a)), but its members `internalResistanceMohm`,
  `roundTripEfficiencyPct` and `expectedLifetimeCycles` were `public`,
  probably because they share names with the model-level figures at the top
  level, which are public. Battery schema v2.8.0 labels them `individual`. No
  audience's view changes, because the serving filter drops the whole object
  for an audience that may not see it. (#388)

  A new test holds every product group's current schema to the rule that no
  member is visible to an audience its enclosing object is hidden from. It
  found eight more members, which it lists as known faults with the reason
  for each:
  - **Six battery fields:** the `name` and `casNumber` of the anode, cathode
    and electrolyte material arrays. They come from a shared definition whose
    members collide with `criticalRawMaterial`'s public ones, so relabelling
    them needs a change to how shared definitions are read.
  - **Two electronics fields:** `criticalRawMaterials[].name` and
    `countryOfOrigin`. The CRM Act does not decide them, since its Art. 28 and
    29 do not reach a smartphone or tablet; they wait on the same
    shared-definition problem as the battery arrays and on a new electronics
    schema version.

- **Two actions were pinned to a commit that upstream has since replaced, and
  one of the pins named the wrong channel.** `dtolnay/rust-toolchain` and
  `taiki-e/install-action` publish a side commit per channel or tool and rewrite
  it as their main line moves, so a pin to one is a pin to a commit no branch
  contains. The content was checked and is upstream plus one line, but a pin the
  new workflow lint has to be told to ignore is one it cannot watch.
  `rust-toolchain` is now pinned to the `master` commit those side commits were
  built on, with the toolchain passed as an input, which runs the same code, and
  `install-action` to a release tag, with the tool passed, which Dependabot can
  now move. `fuzz.yml` said it pinned the `nightly` commit and in fact pinned the
  `stable` one; it ran only because `cargo +nightly` installs a toolchain it does
  not find. It now asks for `nightly`. (#412)

- **A proof of registration generated before the registration it reports said a
  field was missing.** `ProofOfRegistration::validate` refused it as
  `MissingRequiredField("generatedAt")`, naming a field that was present. It is
  now `RegistryValidationError::ProofPredatesRegistration`, carrying both
  times. (#98)

- **The semver report put ten error annotations on every pull request.**
  cargo-semver-checks builds its baseline in a copy of the repository under
  `target/semver-checks/`, and the rust-cache post-job cleanup failed to open
  directories inside it. The job stayed green, so the errors read as noise on a
  passing check, and the copy was saved into the cache. The job now removes it
  before the post-job steps run. (#412)

### Documentation

- **The key store's docs still described the migration it replaced.**
  `KeyStore` said a legacy store is migrated on its first write, and
  `open_and_migrate` said an Argon2id store opens the same as with `open`.
  Neither is true: `open` refuses every store written before V4, Argon2id ones
  included, and no write ever migrates one. The docs on
  `open_and_migrate`, `migrate_if_needed` and the store envelope now say so, and
  so does the warning `open` logs for a SHA-256 store just before it refuses it.
  Only that log line's text changed. (#472)

- **`PERSISTED-SHAPES.md` did not mention `REMOVED_ENVELOPE_KEYS`.** It is the
  list that makes `Passport::from_stored` refuse a document carrying a renamed
  envelope key instead of reading it with the field silently missing. The
  document now explains it, and lists adding the old key as a step for any
  envelope rename. (#472)

- **Two statements in `dpp_crypto::sd_jwt`'s docs were not true of the code.**
  `digest_of` said it is a free function so a verifier can digest a Disclosure it
  has not parsed yet. No verifier does: `SdJwt::parse` refuses an unreadable
  Disclosure before any digest is computed. It is free because `SdJwt::sd_hash`
  digests a presentation, which is not a Disclosure. The module docs also headed
  a list of seven requirements "Two requirements". No behaviour changed. (#433)

- **The back-up copy's availability period was cited to the wrong place.**
  `BackupCopyPort`'s docs and the port inventory gave the period as ESPR Annex
  III(i), which lists unique facility identifiers. The period is Art. 9(2)(i),
  which has the passport remain available for at least the expected lifetime of
  the product, to be set per product group by each delegated act. Annex III(l),
  the provider's reference, was cited correctly. The README also stops quoting a
  port count: `PORTS.md` is the one place that does.

- **Technical specifications have one home.** README's coverage table and the
  conformity statement each gave their own status for GS1 Digital Link, the
  IDTA AAS metamodel and VC Data Model 2.0, and the two had disagreed. Those
  rows now point at the register. So does the standards list in
  `docs/project/BLUEPRINT.md`, which no longer restates revisions.

- **The conformity statement carried an unsourced regulatory attribution and
  claims that had gone stale.** This was an accuracy pass over
  `docs/regulatory/CONFORMITY.md`, the document addressed to conformity
  assessment bodies. Every claim was re-checked against the tree or a primary
  source, not simply re-read.

  **Unsourced.** The document said Ed25519 was used *"as specified by the ESPR
  implementing guidance"*. No provision of ESPR or of its implementing acts is
  recorded as requiring any signature algorithm. The curve is this library's
  design choice, and the text now says so.

  **Stale against its own sources.**
  - W3C VC Data Model 2.0 was listed as a Candidate Recommendation. It has been
    a W3C Recommendation since 15 May 2025. The README said only "Published";
    its coverage table now points at the standards register, which gives the
    status and date.
  - The CEN/CLC JTC 24 row still said the OJ citation was pending. It now
    matches the README's earlier correction: cited by CID (EU) 2026/1736 on
    15 July 2026, with no conformance claimed.
  - The same row gave the absence of the standard texts as the reason no
    clause-by-clause mapping existed, while the same document cites
    EN 18219:2026 clause 6.3.2. That reason is gone.
  - The row's forward-looking line about EN 18239 and EN 18246 had no source
    and is removed.

  **Overclaims.**
  - The textile schema was said to cover the fields of the JTC 24 system
    standards. That contradicted the table above it, and also the header of the
    test cited as evidence (`schema_conformity.rs`), which says it is not a
    conformity check. The field set is now described as this library's own.
  - The AAS mapping claimed Catena-X interoperability. It carries
    `urn:odal-node:*` semantics and claims no IDTA or Catena-X conformance, as
    the README already said.
  - `docs/project/BLUEPRINT.md` repeated this Catena-X claim along with
    *"GS1 Digital Link v1.2"*, a revision with no recorded source. Both are
    removed there too.

  **Copies that had fallen behind.**
  - The schema table listed four product groups at their first versions; there
    are twelve. The CI section listed four of the gate's steps. Both sections
    now point at their source (the schemas directory and the `check` recipe)
    instead of restating it.
  - The known gaps described a `jws_verifier` doing "structural checks".
    Verification is cryptographic, and only fetching the DID document is left
    to a host.
  - The known gaps also named StatusList2021. The implementation is W3C
    Bitstring Status List v1.0, and only fetching the list is left to a host.
  - The plugin section promised "no shared memory across plugin calls". That
    is a host property this crate cannot evidence, and it is now described as
    one.

  **Elsewhere.** The document named two audiences it had no basis to address,
  and `GOVERNANCE.md` pointed at a `docs/design/` directory that does not
  exist. Both are fixed.

- **The trusted-list vocabulary was re-read against ETSI TS 119 612 V2.4.1, and
  two of its clause citations were wrong.** `trusted_list` cited V2.3.1, and
  V2.4.1 had since been published. Compared word for word, the two versions
  differ only in wording, cross-references and the schema attachment, so nothing
  the module reads has changed: the service type URIs, the status values, the
  status history and the retention rule.
  - **The citation is not simply moved to V2.4.1.** Implementing Regulations (EU)
    2025/1945 and 2025/1946, which the module's header cites, name V2.3.1
    themselves. Only the template of Implementing Decision (EU) 2015/1505, as
    amended by Implementing Decision (EU) 2025/2164, names V2.4.1. The module now
    says so, and the register row records both revisions.
  - `TrustServiceStatus` described clauses 5.5.1.2 and 5.5.1.3 as both nationally
    defined. Clause 5.5.1.2 is the Regulation's non-qualified service types. It
    also omitted `deprecatedbynationallaw` from the statuses it sets aside.
  - `TrustServiceHistory` put the rule that history is kept even when a service's
    present status would not require it in a note to clause 5.5.1. It is in
    clause 5.4.6.
  - The module header's date for the Art. 51(3) transitional, 21 May 2026, is
    checked against the consolidated text and pinned, which takes the file off the
    list of files that state a figure without a source.
  - A test holds the `looks_qualified` naming convention to every service type
    the standard lists.

  The register row stays `No`: the standard defines the list a scheme operator
  publishes, and this crate consumes lists, so there is no conformance class for
  it to claim.

- **The vocabulary register was re-checked against its sources, and it had drifted.**
  `dpp-vocab` records what other organisations publish. Nine weeks after the last
  reading, seven of the ten records looked at again had moved. Five of the six
  verified records now carry a re-check note:
  - the Commission's battery guidance at the recorded URL is Version 2.0 of
    15 August 2026, not 1.0, with the licence statement unchanged;
  - IDTA released bug-fix versions of the battery passport submodels in
    September;
  - the Catena-X battery model has a 6.1.0, and the generic passport model it
    imports is at 7.0.0;
  - the Battery Pass Consortium's repository now points to BatteryPass-Ready,
    which announced a longlist and a data model 2.0 on 2026-08-27 (neither file
    read yet, so that record stays `tracked`);
  - SEMIC's CCCEV is 2.2.0 where the record said 2.1.0.

  CIRPASS-2's ontology is 2.0.7, not 2.0.5. GS1, schema.org and UNTP had not
  changed. Four repository paths the records cite had moved with the module
  renames and are corrected. A test (`vocabulary_record_paths`) now fails when a
  record cites a path that does not exist, and another pins that nothing under an
  unverified vocabulary's namespace is permitted, which no test did before. Six
  records are added, all `surveyed`, so nothing they name is permitted: the generic
  Catena-X passport model, DIN DKE SPEC 99100, the Publications Office's authority
  tables, the Combined Nomenclature, ECHA's Candidate List and the W3C Data
  Privacy Vocabulary. The directory README's statement that nothing was verified,
  false since August, was corrected.

- **The `dpp-vocab` prose no longer keeps its own count.** The crate README and
  `lib.rs` said how many records are verified, named them, and said how many had
  been re-checked and what they had found; the directory README said how many were
  verified. Each was a copy of the register, and a copy is what drifts. A test now
  builds the sentences from the register (the verified count and list, and the
  terms read) and fails when a file does not contain them, so the next record to
  become verified or the next term to be read fails the build until the prose is
  updated. The sentence about re-check findings is gone: it was history, and the
  records hold it. The pre-release checklist's standards re-read now also says to
  run `just vocab-drift`, so the vocabulary records are re-read at the same point
  as the standards register.

- **`VERSIONING.md` and `GOVERNANCE.md` said CI fails a pull request on a semver
  violation.** No workflow ran the tool. They now describe the two runs that
  exist, a report on each pull request and `just semver` at release, and say
  neither fails the build. The release checklist's standards re-read now says to
  run `just standards-status` first. (#412)

- **`dpp-registry` called its token endpoint structurally wrong, and it is half
  wrong.** IR (EU) 2026/1778 Art. 2(3) defines an authentication token for
  sessions and delegated access between applications and the registry, so a
  token in front of the API fits the act. What a token is not is identity, which
  is the Art. 4 verification by qualified seal or attestation; how a token is
  obtained is unpublished. The crate docs and the compliance notes now say that,
  and the compliance notes no longer say that no type models the proof of
  registration. (#98)

## [0.21.0] - 2026-09-28

### Breaking

- **`PassportRepository` resolves a passport by its identifier, and the two
  by-GTIN lookups are removed.** `find_published_by_gtin` and
  `find_by_gtin_any_status` were the port's only single-identifier lookups and
  were GS1-only, so a passport identified under EN 18219 scheme 2 or 3 could
  not be looked up by its own identifier at all — only by internal
  `PassportId`, which is documented as an opaque link and explicitly not a
  legal identifier. `find_by_identity` is not a third: it needs the product
  group, which a resolver holding a URL does not have.

  `find_by_identifier(&ProductIdentifier, batch_id, serial_number)` replaces
  both. Three things changed and each was a defect:

  🚨 **An identifier does not name one passport.** `Granularity` admits
  `Model`, `Batch` and `Item`, so one GTIN can have a model record, one per
  production run and one per unit — measured, two published passports sharing
  `09506000134352` across two batches. The old methods were documented as
  returning *"the first"*, with no ordering defined: one arbitrary row of N.
  Hence `Vec`, and hence the two narrowing arguments: no batch and no serial is
  the model record, a batch alone is that run's record, and a manufacturer's
  serial names one unit **whatever batch is asked for**, since GTIN and serial
  already identify it. This method does not resolve a printed carrier — see
  `find_by_carrier` below.

  🚨 **Typed, not `&str`.** A bare string invites taking a value from one
  namespace and looking it up in another because both are strings, which is how
  a GTIN came to be scraped out of a carrier URI. The route being served
  already determines the scheme.

  🚨 **No status filter, and no `Option`.** `find_published_by_gtin` folded a
  publication decision into a lookup, so `None` meant "no such product" and
  "exists but unpublished" at once — and a public route must tell those apart
  to serve `410 Gone` rather than `404`. `Option` would also encode an
  invariant this tier cannot enforce: at most one match should be `Published`,
  but nothing in a pure core holds storage to that, and silently picking one of
  two is the defect being removed rather than a smaller version of it.

  Migration: construct a `ProductIdentifier` at the route boundary, pass the
  batch and manufacturer's serial the caller holds, and filter the result on
  `status`.

- **🚨 A printed data carrier now resolves to the passport it was printed for,
  names the level that passport describes, and the operator attributes what the
  label carries.** *(Breaking:
  `dpp_digital_link::build_qr_url` takes the passport and returns
  `Result<Option<String>, _>`; `dpp_digital_link::short_serial` is removed;
  `Passport` gains `carrier_serial`; `AiSpec` gains `cset_82`;
  `ProductGroupAccessPolicy` gains `public_envelope_fields`. Each new field
  breaks an exhaustive struct literal and nothing else. On the wire
  `carrierSerial` is additive — optional in both directions, omitted when
  `None`. `Passport::validate` now refuses a stated `granularity` that the
  record's `batchId` or `serialNumber` contradicts.)*

  **The defect.** The carrier printed `/01/{gtin}[/10/{lot}]/21/{serial}` with
  the serial derived from the passport's own id, while the lookup a resolver
  was documented to use — `find_by_identifier` — compared the manufacturer's
  `serial_number`. The two never met. Measured: a model, a lot and a unit
  passport under one GTIN each resolved to **nothing** through their own
  printed carrier, and a GTIN-only lookup returned the model record alone, so
  lot and unit passports were unreachable from any label.

  **And the carrier claimed the wrong level.** A GTIN with AI 21 is a
  serialised GTIN, which GS1 defines as identifying **one individual** item —
  two identical units carry distinct ones. The carrier printed AI 21 at every
  level, so a model-level passport, whose carrier is on every unit of the
  model, gave all of them one "individual" identity. Regulation (EU) 2024/1781
  Art. 10(1)(f) draws the same three-way line: the data *"shall refer to the
  product model, batch or item"*.

  **Why the fix is not "print the manufacturer's serial".** That was the first
  answer, and the law does not support it. Art. 77(3) of Regulation (EU)
  2023/1542 has the battery passport reached through a QR code *"which links to
  a unique identifier that the economic operator placing the battery on the
  market shall attribute to it"* — the operator's choice, and not necessarily
  the serial stamped on the unit. With a GS1 Digital Link that identifier is the
  GTIN together with the AI 21 serial, so the serial is the part the operator
  attributes.

  - **`Passport::carrier_serial`** is that attribution. When it is `None` the
    carrier uses **`PassportId::default_carrier_serial`** — the same derivation
    `short_serial` made, moved into the domain, carrying no creation time and
    unguessable from a neighbour's. `Passport::effective_carrier_serial` answers
    either way, and the carrier and the lookup both read it. `validate` refuses
    an attributed serial that is not one to twenty GS1 CSET 82 characters, and
    the field is in `PROTECTED_PATCH_FIELDS`: a label already on an object must
    keep resolving.
  - **`Passport::carrier_qualifier`** chooses what follows the GTIN from the
    passport's `granularity`, as a **`CarrierQualifier`**: nothing at model
    level (`/01/{gtin}`), the batch in AI 10 at batch level, and the effective
    carrier serial in AI 21 at item level — or when no level is stated, which
    is every passport today, since no adopted act fixes one. An unstated level
    keeps the serial because `None` means "not stated", not "model", and a
    serial keeps each label naming one passport. `validate` holds a stated
    level to the identifiers the record carries: no `batchId` or
    `serialNumber` at model level, and at batch level a `batchId` of one to
    twenty GS1 CSET 82 characters and no `serialNumber`. Below batch level the
    lot stays free text, since nothing prints it.
  - **`PassportRepository::find_by_carrier(&ProductIdentifier, &CarrierQualifier)`**
    resolves a label, comparing the same qualifier the carrier was built from.
    A serial matches at **any** level, so a serial label outlives a passport
    that later states a level; model and batch labels match only the stated
    level. `Vec`, because an amendment carries its predecessor's serial forward
    and one label then names the chain. Defaulted, so no implementation stops
    compiling; a real store indexes the effective serial, which for the default
    is the last twenty hex digits of the id's canonical text.
    **`DigitalLink::carrier_qualifier`** reads the qualifier back off a parsed
    label, and answers `None` for a link no carrier here prints.
  - **`build_qr_url(resolver_base, &Passport)`** builds from that same
    qualifier, `Ok(None)` for a passport without a GTIN, and refuses a serial or
    lot GS1 would reject rather than printing it. **AI 10 is emitted only at
    batch level**, where the lot is what the carrier identifies; below it the
    serial alone resolves the label, and a lot there is operator free text this
    crate cannot vouch for on a physical product.

  **The Art. 77(3) identifier has one home.** The carrier identifier is it, so
  the battery content gate no longer requires `batteryPassportNumber`. The field
  still reads, and battery schema v2.7.0 documents it as superseded — two
  fields for one identifier could only disagree.

  **A battery's identifying batch and serial are public.** Art. 38(6) of that
  Regulation has a battery bear *"a model identification and batch or serial
  number, or product number or another element allowing their identification"*,
  Annex VI Part A point 2 puts that on the label, and Annex XIII point 1(a)
  makes Annex VI Part A publicly accessible. The envelope classed `batchId` and
  `serialNumber` `Restricted` for every product group, which withheld exactly
  that. A schema may now open fields from **`GROUP_OPENABLE_ENVELOPE_FIELDS`** —
  those two, and nothing carrying a proof — with `x-public-envelope-fields`, and
  battery v2.7.0 does. Regulation (EU) 2024/1781 Art. 10(1)(g) is what makes
  access a per-product-group question. The opening applies to the top-level
  envelope key only, travels with the schema version that declared it, and
  reaches the public view, the AAS projection and SD-JWT issuance through one
  composition, `ProductGroupAccessPolicy::for_passport`, which `redact_passport`
  now uses instead of composing its own. Every other product group, and a
  battery on an earlier version, is unchanged.

  **CSET 82 is checked, and checked by GS1.** `dpp_rules::common::identifier`
  gains `check_gs1_serial`, `check_gs1_lot`, `is_cset_82`,
  `MAX_GS1_SERIAL_CHARS`, `MAX_GS1_LOT_CHARS` and `Gs1ValueRejection`, shared by
  the domain's check and the parser. `DigitalLink::parse` now refuses a value
  outside CSET 82 in an AI that is `X` throughout — AI 10 and AI 21 among them —
  with `DigitalLinkError::OutsideCset82`, where it accepted it before. The GS1
  syntax dictionary names CSET 82 without enumerating it, and the text that
  does is not held here, so the table is ours; the oracle corpus now carries
  every printable ASCII character in a serial and in a lot, and GS1's Barcode
  Syntax Engine agrees with every verdict.

  🚨 `an_item_serial_does_not_change_the_carrier` used to compare a stored
  `qrCodeUrl` string with itself after setting an unrelated field, so it could
  not fail. It now builds the carrier.

  **Migration.** Call `build_qr_url(base, &passport)` where you passed a GTIN,
  a derived serial and a batch, and handle `Ok(None)` for scheme 2 and 3
  passports. Replace `short_serial(id.0.as_bytes())` with
  `id.default_carrier_serial()`. Resolve a label with `find_by_carrier`, given
  the qualifier `DigitalLink::carrier_qualifier` reads off it — not with
  `find_by_identifier`, which infers a level from which identifiers a record
  holds rather than reading the level it states. When amending a passport, set
  the successor's `carrier_serial` to the predecessor's
  `effective_carrier_serial()`. Before stating a `granularity`, make the
  record's `batchId` and `serialNumber` agree with it. Labels already printed
  keep resolving: their AI 21 is the default derivation, a serial matches at
  any level, and a lot before the serial is not read — unless that lot holds a
  character outside CSET 82, in which case the parser now refuses the link, as
  GS1's engine always did.

- **`ProductIdentity.gtin` is now `identifier`, and the struct also carries
  `serial_number`.** *(Breaking: the field name, its wire key, and exhaustive
  struct literals.)*

  **The rename is not cosmetic — the old field could not answer.** It held
  `ProductGroupData::gtin`, which returns `None` for an identifier issued under
  EN 18219 scheme 2 or 3. So `from_passport` returned `None` for a perfectly
  well-identified passport, the import delta-matcher found no existing record,
  and the import wrote a **duplicate** rather than updating the passport it was
  looking at. The field now holds `ProductIdentifier::as_str`, so a scheme 1
  identity is the same 14-digit GTIN as before and existing keys are unchanged.

  🚨 **The wire key changes with it, and there is no alias.** The struct
  serialises its fields under their own names, so a document written as
  `{"gtin": …}` no longer deserialises: `identifier` has no `#[serde(default)]`
  and its absence is a missing-field error, not an empty value. Anything that
  persisted or transmitted a `ProductIdentity` has to migrate the key. This is a
  lookup key built from a passport on demand, not a stored passport, so no
  `Passport` document is affected.

  🚨 **`serial_number` closes the other half.** Without it the type's claim
  to be an *exact* compound identity was false at item level: two published
  passports differing only in serial produced the **identical** identity. That
  is the key the import delta-matcher uses to classify a row as create /
  update_draft / conflict_published **before any write**, so a second unit
  matched the first and would have been written as a change to it. That field is
  additive on the wire (`#[serde(default)]`).

- **The AAS shell says what the asset *is*, and `build_aas_from_passport` takes
  an `AssetIdentity` instead of `gtin: &str`.** The shell wrote that string into
  two places that each assert something about it — a `specificAssetId` **named**
  `gtin`, and a `globalAssetId` of the form `urn:odal-node:product:{value}` —
  and checked neither. While every product carried a GTIN both happened to be
  true. EN 18219 admits two self-issuing schemes that have none, so both became
  false for exactly the passports the identifier work exists to enable.
  Measured before the change:

  ```text
  specificAssetIds = ["gtin=did:web:acme.example.com:b:1", …]
  globalAssetId    = urn:odal-node:product:did:web:acme.example.com:b:1
  ```

  A DID filed under a GS1 label, inside a URN whose namespace-specific string is
  another URI scheme — and for a `urn:` value, a URN nested inside a URN.

  `AssetIdentity::Product(&ProductIdentifier)` derives the name from
  `ProductIdentifier::value_kind`, so the label cannot disagree with the value.
  `AssetIdentity::Named { name, value }` keeps the caller-chosen identity that a
  file export, an AASX package or an unsold-goods disclosure needs — and
  **refuses the three names a scheme derives**, because
  `Named { name: "gtin", value: <a DID> }` is the old defect spelled out.
  `AssetIdentity::from_passport` covers the common case; its `None` is a real
  answer, not a failure.

  🚨 **A value that is already a URI is no longer wrapped.** Scheme 2 links and
  scheme 3 DIDs are identifiers in their own right; only a bare GTIN needs the
  URN.

  Migration: pass `AssetIdentity::from_passport(&passport)` where you passed a
  GTIN, and decide explicitly what a passport without an identifier is.

  🚨 **A caller-chosen value is validated, because nothing downstream is.**
  Measured against `aas-core3.0` 1.1.4, the AAS reference implementation
  **accepts** `urn:odal-node:product:asset 1` (a raw space),
  `urn:odal-node:product:` (no namespace-specific string at all) and an
  embedded tab — it verifies `globalAssetId`'s length, not its syntax. An empty
  or whitespace-bearing `Named` value is therefore refused here with
  `AasError::UnusableAssetIdentity` rather than percent-encoded, since encoding
  would make the shell's identifier a different string from the one the caller
  supplied — its own kind of false statement. A `Product` value needs no such
  check: all three arms of `ProductIdentifier` already refuse whitespace.

- **The shell's `serialId` carried the passport UUID; it now carries the
  serial.** `passport.serial_number` — a real envelope field — was never read by
  this crate at all, while the internal passport id, documented as an opaque
  link and explicitly *not* a legal identifier, was published under a name an
  integrator reads as the unit's serial. The UUID is still emitted, as
  `passportId`. `serialId` appears only when there is a serial, and because
  `serial_number` is a non-public field it reaches only an audience entitled to
  it — which the old slot bypassed entirely by not being the field it claimed.

- **`assetKind` follows the registration level.** It was hardcoded `"Instance"`
  under a doc comment asserting a passport "describes one manufactured item or
  batch, never a product type definition". `Granularity::Model` is exactly a
  product type definition — one passport covering every unit sharing a model's
  specifications — so the claim was false for one of the three levels the model
  admits. `Model` now yields `"Type"`; `Batch`, `Item` and "not stated" keep
  `"Instance"`.

- **`RegistrationRequest` carries the passport's EN 18219 identifier, and
  refuses to be built without one.** 🚨 Until now the request carried nothing
  identifying the product — `passport_id`, operator, facility, carrier URI,
  granularity, commodity code, back-up, provider, and no product identifier.

  An adapter therefore had to invent one, and the one that exists scraped a GTIN
  out of the carrier URI and fell back to the **internal passport UUID** when
  there was none. That was harmless while every passport carried a GTIN; the
  identifier work in this release makes the fallback reachable for exactly the
  passports it introduced, so a scheme 2 or 3 passport would be registered with a
  public authority under a value meaningless outside the issuing node. Nothing
  catches it: `dpp_registry::ProductIdentifier::validate` checks structure only
  for `"gtin"`, so an invented scheme passes unexamined.

  `from_published_passport` now populates it from the product group data and
  refuses a passport that identifies nothing, through the same `ValidationErrors`
  path as the other required fields.

  **The refusal hangs on IR (EU) 2026/1778 Art. 9(2)(a), not Art. 8.** Art. 8
  registers a *passport*: 8(8) generates the registry's own *registration*
  identifier, and 8(9)(a) is a Commission storage duty qualified *"where
  relevant"* — neither obliges an operator to supply a product identifier. Art.
  9(2) does: a proof of registration *"shall contain at least … (a) the unique
  product identifier"*, unqualified, where (b) and (c) beside it are both
  *"where relevant"*. A registration that could never yield a valid proof is
  defective when it is built. And the UUID fallback could not have stood in
  anyway — ESPR Art. 2(30) defines the identifier as one *"enabling a web link
  to the digital product passport"* and Art. 10(c) requires Annex III (EN 18219
  clause 5) compliance, neither of which a node-local UUID meets.

  **`UnsoldGoods` is the case that refusal names**, and it is not a defect: an
  Art. 24–25 discard disclosure covers a financial year across many products and
  identifies no single one. A disclosure is not a product registration, and
  saying so is better than an `Option` that lets it through unnamed.

  **`ProductGroupData::Other` registers on the identifier it carries.** `Other`
  is the forward-compatibility escape hatch — a passport for a product group
  added to the catalog after this crate shipped round-trips through it
  verbatim, which is what makes adding a product group *"a data change rather
  than a release"*. Its untyped payload is read for a `productIdentifier`
  through the same EN 18219 clause 5 parser the typed variants use, so such a
  passport registers without a release. One that carries none, or one that does
  not parse, is refused: **in 0.20.0 it was not rejected, it was registered under
  the internal UUID** — the fallback above, reached exactly because an untyped
  group rarely carries a GS1 carrier. Registering a meaningless identifier with a
  public authority was a defect; refusing is not.
  See the `UnmodelledPayload` entry below for the shape that carries it.

  The field is `Option` on the struct for the **wire**, not the rule: this type is
  queued in a consumer's outbox across restarts, and a newly required field makes
  every already-queued row undeserialisable. The rule lives in the constructor; a
  `None` arriving at an adapter came from an older queue.

- **`EuRegistryEnvelope::payload` is now `submission`, and carries a
  `RegistrationSubmission` rather than one `RegistrationPayload`.**

  The registry's unit is the submission, and this crate already said so — in
  `submission`'s module docs (*"a property of an act of submitting, which may
  carry many passports and may fail as a whole"*), on `SubmissionOutcome::Failure`
  (👁️ User Guide v1.02: *"if a single DPP has an error, all the DPPs in the same
  submission will be rejected"*), and in `MAX_PASSPORTS_PER_SUBMISSION = 100` and
  `MAX_SUBMISSION_BYTES`. What it did not have was a type that could hold more
  than one passport, so both caps were unenforceable, the all-or-nothing rule had
  nothing to apply across, and `SubmissionReceipt`'s single correlation
  identifier covered a unit nothing could express.

  A consumer built against a one-passport envelope meets batch rejection for the
  first time in production, with retry logic written for the wrong failure unit.

  **Migration.** `RegistrationSubmission::single(payload)` where you built an
  envelope, and `::new(vec![…])` for a batch. The submission serialises as a bare
  array — the wrapper is ours and does not reach the wire, so the envelope's JSON
  gains a `submission` array in place of a `payload` object.

  The bound is an invariant: the passports are private, `new` is the only way to
  build a multi-passport submission, and deserialisation is routed through the
  same check. A stored submission of two hundred passports is one the registry
  would refuse, and a document is as much an input as a constructor argument.

  🚨 **`validate` stops at the first failure and reports its index**, rather than
  collecting every error. Collecting would be friendlier and would misdescribe
  the registry: the outcome is refusal of the submission, not a list of
  per-passport verdicts, and a caller handed several errors will build a UI
  implying the rest were fine. They were not accepted either. The index is what
  makes a total refusal actionable — the registry assigns no per-passport record
  to point at, because there are no records.

- **`RegistrationRequest::from_published_passport` returns a `Result`.** It
  defaulted three fields to `""` when the passport did not carry them — the
  operator identifier, the facility identifier and the data carrier URI — so an
  incomplete passport produced a request that *looked* complete, with every
  field populated and nothing optional left unset.

  Downstream it was refused as `InvalidOperatorId { scheme: "vat", value: "" }`,
  which names the scheme it was given rather than the absence it was not. 🚨 And
  whether it was refused at all depended on the scheme:
  `validate_operator_scheme` accepts every unrecognised scheme **without looking
  at the value**, so the same empty identifier under `"did"` passed validation
  entirely and would have been submitted as though it identified someone. A
  registration is the one outbound surface where an empty value is a statement to
  a public authority rather than a local mistake.

  The port's own transfer documentation already recorded this shape — *"it could
  only send empty strings for data the system had already collected"*. There the
  adapter had no room; here the constructor had the room and filled it with
  nothing.

  It now returns `ValidationErrors` naming **every** missing field, not the
  first. That is the opposite of `RegistrationSubmission::validate`, deliberately:
  there the registry's own outcome is one refusal of the whole submission and
  listing per-passport verdicts would misdescribe it, whereas here nothing has
  been sent and the caller is fixing their own passport — a round-trip per
  missing field is a worse answer than a list.

  **Migration.** `?` or `.expect(…)` at the call site. The `operator` argument's
  own fields are still not checked: they are the caller's input rather than
  something derived from the passport, so an empty legal name is a different
  class of mistake and is caught where the payload is validated.

- **`PassportStatus::Archived` is now `PassportStatus::Retired`, and its wire
  value is `"retired"`.** *(Breaking twice over: the variant rename breaks
  anything matching on `PassportStatus`, and the wire value change breaks
  anything reading stored records. `"archived"` is **not** accepted on
  deserialisation — see below.)*

  **Migration:** rename the variant at every match site and construction site,
  and change any persisted or transmitted `"archived"` to `"retired"`. There is
  nothing else to do: the variant's meaning is unchanged — post-retention,
  immutable, still readable — and every transition into and out of it is the
  same.

  **Why.** EN 18221:2026 (*Digital product passport — Data storage, archiving and
  data persistence*), one of the six standards cited by Commission Implementing
  Decision (EU) 2026/1736, uses "archiving" for something else: its clause 4.2
  is the retention of **historical versions of a passport that is still live**,
  beginning at the first change to the initial passport, kept for the passport's
  lifetime, each version carrying the same access restrictions as the
  corresponding current one. This variant was a terminal *publication* state
  reached once a record stops changing. The collision is between a status and a
  functionality, so no doc comment on the variant could remove it — anyone
  mapping this vocabulary onto EN 18221 by name ticks a box that is not ticked.

  **Nothing was removed — the word changed owner.** Clause 4.2 archiving is a
  real obligation and "archiving" is the right word for it; what it is not is a
  status. So the vocabulary is now one word per meaning rather than one word for
  three: **archiving** is the retention of a live passport's historical versions,
  **retired** is the terminal publication state, and the ESPR **Art. 10(4)
  back-up copy** — the independent third-party replica behind
  `ports::backup::BackupCopyPort` — is the third, a copy of a record rather than a
  history of one. Two uses elsewhere are compound and stay as they are: the
  keystore's *archived keys* and a seal's *archival timestamp*.

  **Why the old wire value is refused rather than aliased.** `"published"` is
  kept as an alias for `"active"` because the two words mean the same thing.
  `"archived"` does not — and it is precisely because the word still means
  something here, just not this, that it cannot also be read as a status. It is
  refused with a message that names `retired`, says why, **and says the word was
  not dropped**, rather than with a bare unknown-variant error: a reader told
  only that `archived` is gone concludes this system does not archive, which is
  the opposite of true.

  **Why now.** This is the cheapest it will ever be and it gets monotonically
  more expensive: nothing is deployed, so the set of records carrying the old
  value is empty. `no_status_serialises_to_the_vacated_word` keeps the word
  vacated as a property, so a variant added later cannot quietly take it back.

- **`ports::archive` is now `ports::backup`, and `ArchivePort` is
  `BackupCopyPort`.** *(Breaking: the module path, the trait, its two renamed
  methods, three renamed types and two renamed receipt fields.)*

  **Migration**, mechanical and compiler-caught in full:

  | Was | Is |
  |---|---|
  | `ports::archive` | `ports::backup` |
  | `ArchivePort` | `BackupCopyPort` |
  | `ArchiveReceipt` / `ArchiveStatus` / `ArchiveVerification` | `BackupReceipt` / `BackupStatus` / `BackupVerification` |
  | `GhostArchive` / `stub::InMemoryArchive` | `GhostBackup` / `stub::InMemoryBackup` |
  | `ArchivePort::archive` / `::update_archive` | `BackupCopyPort::store` / `::update` |
  | `ArchiveReceipt { archive_id, archived_at }` | `BackupReceipt { backup_id, stored_at }` |

  `retention_until`, `verify` and `retrieve` are unchanged, as are
  `BackupStatus`'s four variants and their `SCREAMING_SNAKE_CASE` wire forms.
  Nothing persists these types today, so the field renames cost a recompile and
  no data.

  **Why.** This port is the one place the word "archive" was ours to choose, and
  we chose wrong: Art. 10(4) calls the thing a **back-up copy**, lodged with the
  Art. 2(32) independent provider. Renaming the status without renaming this
  would have left two archives in one system — which is the collision the status
  rename exists to end, moved rather than removed.

  **One documented requirement is corrected with it, though not for the reason
  it first looked like.** `update_archive` claimed the provider "MUST store the
  new version while preserving the full version history". The duty is not
  misattributed — EN 18221 clause 4.2 does expect archived versions to be held
  by the back-up provider as well as by the main one, so a provider may well owe
  a history. What was wrong is that the sentence sat on a method that cannot
  discharge it: this trait's `retrieve` answers with one `Passport` and nothing
  on it is versions-shaped, so a reader met a requirement stated as satisfied by
  a port with no way to satisfy it. `BackupCopyPort::update` now says what it
  does hold, and names the obligation it does not express.

- **A GTIN is no longer required to create a passport: every product group's
  identifier becomes `ProductIdentifier`, a union of the three EN 18219 clause 5
  ID schemes.** *(Breaking: `pub gtin: Gtin` becomes
  `pub product_identifier: ProductIdentifier` on all eleven typed payloads, the
  wire key `gtin` becomes `productIdentifier`, the `ProductGroupPayload` trait
  swaps which of the two methods an implementor must write, and every product
  group gets a new schema version. Stored documents are **not** broken — see the
  lens below.)*

  🚨 **An outside implementor of `ProductGroupPayload` stops compiling.**
  `fn gtin(&self) -> Option<&str>` was required and is now provided, derived from
  the new **required** `fn product_identifier(&self) -> Option<&ProductIdentifier>`.
  An existing impl therefore still satisfies `gtin` — it simply overrides the
  default — while failing to satisfy the trait at all, so the error names the
  missing method rather than the one that moved. Implement
  `product_identifier` and delete the `gtin` override: overriding it is asking a
  payload a question only one of the three schemes can answer, and nothing in
  this workspace does.

  ✅ COMPLIANCE-PIN: **EN 18219:2026 clause 5.1** — an identifier satisfies
  clause 4's general principles **and** complies with **one of** clause 5's ID
  schemes. They are alternatives.

  | Variant | Scheme | External dependency |
  |---|---|---|
  | `Gs1 { gtin }` | 1, GS1 Digital Link | a GS1 Company Identification Number |
  | `IdentificationLink { url }` | 2, EN IEC 61406-1/-2 | **none — self-issuing** |
  | `Did { did }` | 3, W3C DID v1.0:2022 | **none — self-issuing** |

  **Why.** `gtin: Gtin` — not `Option<Gtin>` — made a GTIN structurally
  mandatory, so an operator without GS1 membership could not create a passport
  at all: not a degraded one, not one with a warning. The standard says such an
  operator can hold a fully conformant identifier, and its Annex B Table B.4 sets
  the prerequisites side by side — every scheme needs a registered web domain,
  and scheme 1 *additionally* needs the CIN. A choice of issuer was being
  expressed as a compile error.

  **Migration.** Construct with `ProductIdentifier::gs1(gtin)` where you built a
  `Gtin`. Reads are unaffected: `ProductGroupPayload::gtin` and
  `ProductGroupData::gtin` still exist and still return `Option<&str>`.

  🚨 **Their `None` now means two things.** It meant "this group carries no
  identifier"; it now also means "the identifier is scheme 2 or 3, which have no
  GTIN". A caller reading `None` as *not a product* is wrong — use
  `product_identifier()`, which always answers.

  **Stored documents read forward, and that is tested rather than asserted.** One
  lens per product group wraps a stored `gtin` as a scheme 1 identifier. It is
  total: every record written against a previous version carried a GTIN because
  the schema required one, and a GTIN *is* a scheme 1 identifier, so nothing is
  invented and nothing is dropped. `schema_compat.rs`'s frozen fixtures — one per
  `(product group, version)`, including every pre-existing one — all still read
  through `Passport::from_stored`.

  **Three lens gaps that predate this and it exposed.** `electronics`
  1.0.0→1.1.0, `electronics` 1.2.0→1.3.0 and `furniture` 1.1.0→1.2.0 were missing
  from the catalogue. They did no harm while a record's shape happened to survive
  the jump, and the compat check only fails on a version whose *final* hop is
  missing — so a broken middle stayed invisible until this made the last hop
  mandatory for every group. Added, with the furniture one refusing a
  `productType` of `mattress` rather than reclassifying a product the group no
  longer covers.

  **Two limits recorded on the type rather than left to be discovered.** Scheme
  2's format is specified by EN IEC 61406-1/-2; those rules are not applied here.
  The value is checked only to be an absolute `http(s)` URL, and passing that is
  *not* a conformance claim. Scheme 1's ASC MH10.8.2 branch is not modelled,
  because nothing here issues one.

  **Reading is held to the same rules as constructing.** Deriving `Deserialize`
  built the two self-issuing arms field-by-field and never called their
  constructors, so a stored identification link or DID that `ProductIdentifier`
  refuses to build read back happily; `Gtin` never had the problem, because it
  validates inside its own `Deserialize`, which is what made scheme 1 look like
  proof the other two were covered. Deserialisation now goes through the
  constructors, closed here rather than left to the change that first persists
  one — a document is as much an input as a constructor argument, and this is the
  last moment at which no such document exists.

  That made the two shape checks worth stating exactly, since they now also
  decide what is *readable*. A scheme 2 link must carry an authority, not merely
  something after `https://`: `https:///p/1` and `https://?q` were accepted. A
  scheme 3 DID must satisfy the W3C DID v1.0 clause 3.1 grammar for
  `method-specific-id`, so `did:web: ` and truncated `%` escapes are refused
  rather than stored as identifiers nothing resolves.

  The AAS projection's `gtin` property becomes `productIdentifier`, and
  `gtin_enforcement.rs`'s structural tripwire now guards
  `product_identifier: ProductIdentifier` — the check digit is validated one
  level further in, so losing the type would lose the validation without losing
  a field.

- **Four fields added to types a caller constructs, which breaks exhaustive
  struct literals and nothing else.** Each is optional, additive on the wire, and
  described in full under Added — they are listed here only because a literal
  naming every field stops compiling.

  | Crate | Type | New field |
  |---|---|---|
  | `dpp-domain` | `ElectronicsData` | `repairability_index_inputs` |
  | `dpp-domain` | `ElectronicsData` | `index_scope_exclusion` |
  | `dpp-domain` | `ports::registry_sync::RegistrationRequest` | `service_provider` |
  | `dpp-registry` | `RegistrationPayload` | `service_provider` |

  This list is `cargo-semver-checks`' `constructible_struct_adds_field` run
  against the published 0.20.0, not a hand search. Every other addition it
  reports belongs to the identifier migration and is recorded above, with the
  field each one replaces.

- **`ProductGroupData::Other` holds an `UnmodelledPayload`, whose fields are
  private.** *(Breaking: `Other { product_group, data }` is now
  `Other(UnmodelledPayload)` — match it as `Other(p)` and read
  `p.product_group()` and `p.data()`. It can no longer be built with a struct
  literal; use `ProductGroupData::other`. The wire is unchanged.)*

  An untyped payload now answers `product_identifier()` — and through it
  `gtin()` — with the `productIdentifier` it carries, parsed through the same
  EN 18219 clause 5 deserialiser the typed variants use. So a product group added
  to the catalog after this crate shipped registers, prints a carrier and
  resolves like any other, instead of needing a release first. A value that
  does not parse leaves the payload with no identifier rather than failing to
  deserialise: an untyped group has to keep round-tripping whatever it carries,
  and a fetched passport cannot be rewritten to fix it.

  **Why the fields went private.** The identifier is read once, when the
  payload is built, so a caller able to replace `data` afterwards would leave a
  carrier or a registration naming an identifier the signed passport does not
  contain. And the struct literal was already a way round `ProductGroupData::other`,
  which refuses a typed tag — a second representation of battery that compares
  unequal to the first — and a non-object payload, which serialises untagged
  and slips past the fail-closed reduction a view applies to a group with no
  policy. Neither door is open now.

  **Migration.** For a `ProductGroupData::Other { product_group, data }` literal,
  set `data["productGroup"]` to `product_group` first and then call
  `ProductGroupData::other(data)`, handling its `Option`: the tag is now read
  from `data` alone, and an object that lacks one becomes `"other"` rather than
  keeping the tag the old field carried beside it. Replace patterns
  `Other { product_group, .. }` with `Other(p)` and `p.product_group()`.

### Added

- **`Validator::require_object`** in `dpp-plugin-sdk` — the counterpart to
  `require_non_empty_array` for a schema-required field whose value is a nested
  object. Presence only: `present` is `input.get(key)` with no path traversal,
  so nothing at this tier can assert a field *inside* the object. An empty
  object is refused, because it satisfies "present" while carrying none of what
  made the field required.

- **`Validator::require_product_identifier` — the EN 18219 clause 5 check that
  replaces `require_gtin` for product group data.** Validates the object against
  the scheme that issued it: scheme 1 keeps the GTIN check digit test the bare
  field used to get, scheme 2 requires an absolute `url`, scheme 3 a `did` under
  one of the three methods clause 5 names.

  The three are **alternatives, not a hierarchy**, so the branch is chosen by
  the declared scheme rather than every record being asked for a GTIN — which is
  what made schemes 2 and 3 unusable. An unmapped scheme is refused rather than
  skipped: `"passport_id"` is exactly the kind of invented scheme that otherwise
  passes unexamined, and it now fails at the plugin tier too.

  `require_gtin` remains, and is still correct for a bare GS1 field — the
  scheme 1 branch applies the same check-digit test it does.

- **EN 18219 clause 5 identifier syntax has one home, `dpp-rules`.** The scheme
  2 and 3 rules existed twice — in `dpp_domain::identifier::ProductIdentifier`
  and, once the payloads moved to `productIdentifier`, again in the plugin SDK.
  The copies disagreed: the plugin tier accepted `https:///acme/1` and
  `did:web: ` because it tested a prefix and a non-empty remainder, where the
  domain tested the authority and the W3C DID grammar. Since a plugin is the
  first thing to see product group data, the weaker copy was the one on the
  outside. `dpp_rules::common::identifier` now holds `is_absolute_web_url`,
  `check_did` and `DID_METHODS`, and both tiers call it.

- **An EN 18219 identifier converts into the registry's product identifier.**
  Two types shared a name across a crate boundary —
  `dpp_domain::identifier::ProductIdentifier`, the clause 5 scheme enum, and
  `dpp_registry::ProductIdentifier`, the wire struct — and nothing converted
  between them. Every consumer registering a passport wrote the mapping itself.

  🚨 **The `scheme` string is where an invented mapping goes wrong without
  failing.** `ProductIdentifier::validate` checks structure only when the scheme
  is `"gtin"`, so a DID mislabelled `"gtin"` is refused loudly while one
  mislabelled `"gtn"` passes validation and is submitted as though it identified
  something.

  `SCHEME_GTIN`, `SCHEME_IDENTIFICATION_LINK` and `SCHEME_DID` state the values
  once. `"gtin"` rather than `"gs1"`, because the registry's `scheme` names *what
  the value is* and its own examples are value kinds — the domain enum's `"gs1"`
  tag names the clause 5 *scheme*, which is a different question and coincides
  only for schemes 2 and 3. Scheme 2 has no precedent anywhere, so it reuses the
  domain's own persisted tag rather than inventing a third spelling for something
  that already has two.

  `PRODUCT_SCHEME_BASIS` records that **all three are `RegistryBasis::Assumed`**
  — no published specification names any of them and none has been observed;
  `"gtin"` and `"did"` have in-crate precedent, which is a convention of ours and
  not evidence about the registry. A test fails if one is ever quietly relabelled
  as observed, and another fails if two schemes come to share a value, which
  would file a DID and a link under one name while validating and round-tripping
  perfectly.

  `TryFrom` rather than `From`, because
  `dpp_domain::identifier::ProductIdentifier` is `#[non_exhaustive]`: a match on
  it cannot be exhaustive from another crate, so a scheme added upstream and not
  mapped here arrives as a wildcard. A wildcard producing a scheme string would
  label it as though it had been mapped; `UnmappedIdentifierScheme` refuses and
  names the value instead, which is the loudest a downstream crate can be.

- **`dpp-registry` now states what backs each of its wire details, as data.**
  Every endpoint path, header and status code in that crate already said in prose
  whether it had been observed somewhere or invented to fill a gap — 👁️ against
  ⚠️. That is the right thing to record and the wrong place to keep it, because
  nothing that acts on those values can read a doc comment.

  `RegistryBasis` is `Observed { on }` or `Assumed`, reusing the
  `Sourced`/`Assumed` distinction `CitationBasis` and `ParameterBasis` already
  draw: *did anyone go and look*. `endpoint::ENDPOINT_BASIS` carries every wire
  constant the module declares, `endpoint::basis_of` answers for one, and
  `EuRegistryErrorKind::http_status` returns the status **with its basis**.

  **Why it is worth a type.** A mock registry built on these types is
  self-consistent by construction — it agrees with the client because both come
  from the same source. That catches serialisation drift and state-machine
  mistakes and is worth having; it is not evidence of registry conformance, and
  a green run looks identical either way. A mock that can name the basis of each
  route it serves can say which of the two it demonstrated, and a test claiming
  conformance can assert it exercised nothing `Assumed` — currently unassertable,
  and therefore currently untrue by accident.

  Two decisions worth stating. `basis_of` answers `None`, not `Assumed`, for a
  value this crate never declared: `Assumed` is a claim about a route we named,
  and dressing an unrecognised one up as expected would hide a typo or a stale
  pin. And `http_status` answers `None` for `ConnectionFailed`, `Timeout` and
  `InvalidResponse` — no response arrived, or the verdict is this crate's, so
  inventing a number would put a value on the wire no registry chose.

  Every status is `Assumed`, and that is not a placeholder to be quietly
  upgraded: it exists so a mock and a real adapter make the *same* choice rather
  than each guessing, since the mock is the only oracle the adapter is tested
  against and a disagreement between them is invisible. Agreement is all it
  buys. The one status anyone has seen is the replayed-key **409**, which hangs
  off `RegistryErrorBody` rather than any error kind and is now
  `STATUS_IDEMPOTENCY_KEY_REUSED`.

  `http_status` matches exhaustively although `EuRegistryErrorKind` is
  `#[non_exhaustive]`: inside the crate a new kind must be given a status or the
  build stops, where a wildcard arm would hand it one silently. `RegistryBasis`
  has no `Default` for the same reason.

- **A registration can now say *who* hosts the back-up, not just where it is.**
  ESPR Annex III point **(l)** is a passport data point in its own right — *"the
  reference of the digital product passport service provider hosting the back-up
  copy"* — and IR (EU) 2026/1778 Art. 8(9)(c) makes it registration data the
  Commission stores. `RegistrationPayload` carried only `backup_url`, which
  answers a different question: two providers can serve from one domain, one
  provider can serve from many, and a provider can be engaged with no link
  declared at all. The act lists them in consecutive paragraphs — Art. 8(7)(e)
  confirms the link, Art. 8(9)(c) stores the reference.

  `ServiceProviderReference` carries a **name**, plus an optional scheme/value
  pair and country. `RegistrationRequest` gains the matching
  `ServiceProviderRef`, so the field can be populated from the port rather than
  existing and never being reachable.

  **A name alone is a complete reference, and that is the act's doing.** Annex
  III's second paragraph puts the data carrier, the point (b) product
  identifier, the points (g)/(h)/(k) operator identifiers and the point (i)
  facility identifiers under ISO/IEC 15459 conformity — **point (l) is absent
  from that list**. Art. 2(32) defines the role as *"an independent third-party
  authorised by the economic operator"*, a relationship rather than a
  registration. Requiring a scheme would impose a conformity rule the annex
  declines to.

  🚨 **A provider is verified, and verification still yields nothing to reuse.**
  IR (EU) 2026/1778 recital 4 names the role among value chain actors — *"each
  economic operator and value chain actor (such as digital product passport
  service provider, repairer, refurbisher, remanufacturer, recycler) should be
  identified through a verification process"* — so Art. 5 governs it: a legal
  person obtains verified status by proving identity and establishment with a
  qualified electronic seal or a qualified electronic attestation of attributes,
  and Art. 3(f) has the registry holding the resulting list. That produces a
  **status evidenced by a seal**, not a namespace; Art. 5 assigns no identifier,
  so reaching for a registry-issued one would still be inventing it. And Art.
  5(4) caps verified status at the expiry of the electronic identification means
  or three years from verification, whichever comes first — a reference records
  who was named, not that they are verified today.

  🚨 **A declared `backup_url` with no provider named is now refused.** ESPR
  **Art. 10(4)** is unconditional and names the party: *"The economic operator,
  when placing the product on the market, shall make available a back-up copy of
  the digital product passport **through a digital product passport service
  provider**."* So a payload that declares the link has, as a matter of law, a
  provider to reference, and omitting it drops a data point the declaration
  itself proves exists. **Not the converse** — a provider with no link is lawful,
  because Art. 8(7)(e) confirms the link only *"where relevant"*.

  Where a scheme *is* given it must arrive with its value, and goes through the
  same per-scheme check an operator identifier does. The reason is the one
  `OperatorIdentifier::validate` already records: a value with no scheme does not
  say whether it is a VAT number, an LEI or a DID, so it identifies nobody while
  looking as though it does — and the per-scheme check accepts any unrecognised
  scheme, including the empty one, so without this it would pass.

- **The Art. 9 proof of registration is modelled.** Commission Implementing
  Regulation (EU) 2026/1778 Art. 9 creates the artefact that evidences the
  registration obligation was discharged — *"evidence, including vis-à-vis third
  parties, that the registration obligation for that digital product passport has
  been fulfilled"* — and nothing in this workspace carried it.

  It is the only artefact in the registration flow bearing **the Commission's own
  qualified electronic seal and electronic time stamp**, and it binds a hash of a
  **specific passport version** to a registration event. That is the provenance
  chain this workspace already builds locally, terminating in an external
  qualified anchor rather than our own signature. It is what an operator hands a
  market surveillance authority.

  `ProofOfRegistration` carries the five Art. 9(2) points, the generation
  instant, and the seal. `available_until` and `is_available_at` answer the
  Art. 9(4) window.

  🚨 **The ninety days are the registry's retention, not the document's
  validity** — a distinction the issue that asked for this got wrong, and the
  article settles. Art. 9(4) governs what the Commission *makes available*: *"The
  Commission shall make available in the registry … That proof shall remain
  available for a period of 90 calendar days from the date of its generation."* A
  proof already downloaded does not stop being evidence on day 91 and its seal
  goes on verifying. The methods are named for availability so a caller reaching
  for an expiry check has to notice it is asking something else.

  🚨 **And the field list is a floor.** Art. 9(2) says the proof *"shall contain
  at least the following data"*, so the five points are a minimum the Commission
  may exceed. Unknown fields deserialise away rather than being refused:
  rejecting a proof for carrying more than the article compels would refuse a
  lawful document.

  The seal, the Commission time stamp and the version hash are carried opaquely.
  Art. 9(3) requires a qualified electronic seal *"as provided for in Article 38
  of Regulation (EU) No 910/2014"*, and verifying one is a trust-list question
  this crate is in no position to answer — a type that appeared to understand a
  seal would invite a caller to believe it had been checked. Art. 9(2)(e) says
  *"a hash of the version"* and names no algorithm, so parsing it into a typed
  digest would read a choice into the text.

  Nothing generates a proof. Art. 9(1) puts that on the registry and Art. 9(4)
  on the Commission; one this workspace constructed would carry no Commission
  seal and evidence nothing. Validation therefore asks whether what arrived
  carries the Art. 9(2) minimum, not whether it is fit to send — including the
  one internal contradiction the points can express between them, a registration
  that postdates the proof reporting it.

  **Not included:** the retrieval call and where a proof is surfaced. Those sit
  behind the same unpublished-specification door as the rest of the client.

- **The enacted repairability index of Reg. (EU) 2023/1669 now has inputs a
  passport can carry.** `dpp-calc`'s Annex IV point 5 calculator was faithful and
  unreachable: it needs the ten priority parts scored across three part-level
  parameters plus three product-level scores, and `ElectronicsData` carried a
  single declared `repairability_score` — a non-regulatory heuristic on a scale
  the enacted index is not comparable to.

  - **`RepairabilityIndexDeclaration`**, **`PriorityPartScores`** and
    **`ElectronicsData::repairability_index_inputs`** carry the six parameters as
    an operator declares them. Declared values, not a score: nothing here
    computes `R`. That split is the Regulation's own — **Annex IX Table 10** sets
    a verification tolerance, *"The determined value shall not be more than 4 %
    lower than the declared value"*, so the structure is declared-by-supplier,
    re-determined-by-authority.
  - Two checks the annex needs and a schema cannot express:
    `foldable_is_consistent` (the hinge assembly selects between two weight sets,
    so a declaration scoring it under one parameter and omitting it under another
    describes no product the annex can grade) and `scores_are_in_range`.
  - **Electronics schema v1.3.0**, additive. `repairabilityIndexInputs` and
    `indexScopeExclusion` are both optional.

  **No obligation attaches to any of this.** The word "passport" does not occur
  in Reg. (EU) 2023/1669 — the index belongs on the energy label and in the
  product information sheet. Carrying it is a product decision, recorded on the
  types so nobody later cites the Regulation for a duty it does not create.

- **`IndexScopeExclusion` and `dpp_rules::electronics::repairability_index_scope`
  make Art. 1's two carve-outs expressible.** Art. 1 of Reg. (EU) 2023/1669
  excludes *"mobile phones and tablets with a flexible main display which the
  user can unroll and roll up"* and *"smartphones for high security
  communication"*. Both are `DeviceType::Smartphone`, and nothing distinguished
  them, so a determination keyed on the device type alone claimed scope over two
  product classes the Regulation expressly disclaims.

  The predicate also holds the scope difference between the two sibling acts:
  2023/1669 reaches **smartphones and slate tablets only**, while `DeviceType`'s
  four values come from 2023/1670's wider Art. 1(1). A cordless phone and a
  non-smart mobile phone answer `NotCovered`.

  **An undeclared exclusion means *not excluded*, never "unknown".** The
  carve-out is what removes the obligation, so silence cannot grant it — and an
  unrecognised exclusion string does not either. That is the same fail-closed
  direction as `PassportScope::CapacityUnknown` and the opposite arithmetic:
  there the obligation turns on a number, so an unstated number cannot exempt;
  here the exemption is what is stated, so an unstated one does not exist.

- **`PassportRepository` can resolve forward through an amendment.**
  `supersedes_id` answered "what does this passport supersede?" and nothing
  answered the reverse. That direction is the one a reader needs: a superseded
  passport keeps its identifier forever, so where the identifier is the product's
  printed data carrier, anyone holding the physical product arrives at the
  **predecessor** after an amendment.

  The forward pointer cannot simply be stored on the predecessor —
  `supersedesId` is in `PROTECTED_PATCH_FIELDS` and the published body is frozen
  and signed, so writing one is either refused or invalidates the proof. The edge
  exists only as the successor's backward pointer, and reading it usefully is a
  query.

  - **`find_superseding(id)`** — one hop, no status filter (a `Draft` or
    already-superseded successor is still a successor, and which statuses an
    audience may see is domain policy, not storage's). Default body is an
    unindexed `list()` scan for correctness, as `find_by_identity` already does;
    the natural index is on `supersedes_id`, so a real store should override it
    with one read.
  - **`find_superseding_head(id)`** — walks to the head of the chain, which is
    what a carrier resolution actually wants. Written in terms of
    `find_superseding`, so it needs no separate implementation and inherits
    whatever indexed read that gets. It carries the two things every caller would
    otherwise have to get right on its own: a visited set, so a cycle terminates,
    and a hop cap, so an inconsistent store cannot turn one lookup into an
    unbounded sequence of queries.
  - **`MAX_SUCCESSION_HOPS`** (256) — the cap. Deliberately **not** derived from
    any legal limit; no instrument caps how often a passport may be amended.
    Reaching it is an error, never a truncated answer: handing back the furthest
    record reached would hand back a non-head as though it were the head, which
    is the one wrong answer a caller cannot detect.
  - **`DppError::SuccessionUnresolvable`** — the three shapes that have no
    answer: two records claiming one predecessor, a cycle, and a chain past the
    cap. Distinct from `Ok(None)`, which is the ordinary "nothing supersedes
    this". Where two records claim one predecessor, both are equally entitled to
    the claim, so naming a winner would be arbitrary and indistinguishable from a
    real answer.

  *(`DppError` is `#[non_exhaustive]`, and both trait methods have default
  bodies, so nothing stops compiling.)*

- **`Passport::check_category_content`** — the content gate without the Art.
  77(1) scope question, which is what `check_mandatory_content` did before the
  fix above. A node publishing a passport the Regulation does not require is
  better served by a complete one than an unchecked one, but that is the
  operator's call rather than this crate's, so it is a separate function instead
  of the default.

- **`CertificateRef::is_eu_recognised_profile`** — whether a JAdES signature
  carrying this certificate reference is in a format a Member State public sector
  body is obliged to recognise.

  Commission Implementing Regulation (EU) 2026/248 (OJ L, 2026/248 of 3.2.2026),
  which repealed Commission Implementing Decision (EU) 2015/1506, lists JAdES in
  its **Annex I** with one adaptation: it replaces TS 119 182-1 clause 5.1.8 so
  that the `x5c` header parameter **shall be present**, as a signed or unsigned
  header parameter. The unadapted standard leaves `x5c` optional — clause 5.1.7
  asks for *at least one* of `x5t#S256`, `x5c`, `sigX5ts` or `x5t#o`.

  So `Thumbprint` satisfies clause 5.1.7 and Table 1 and carries no `x5c`,
  `Chain` carries `x5c` and fails Table 1, and only `ChainWithThumbprint`
  satisfies both. `Thumbprint` is the first variant, the compact and obvious
  choice, and nothing in the type said that picking it puts the signature outside
  that list — the requirement lives in a **Regulation**, not in the ETSI document
  the module is written against, so a reader checking the code against the
  standard alone would find it perfectly conformant and have no reason to look
  further.

  Naming the property rather than making callers decode the variants follows
  `SealConformanceLevel::survives_certificate_expiry`. `Thumbprint`'s doc comment
  now carries the warning, and a test pins that the EU-recognised form actually
  emits `x5c` — the adaptation itself, not the variant name.

  Nothing is producing a non-conformant signature today: `CertificateRef` has no
  production caller, and `chain_of_der` can only build the conformant form. That
  is why it was cheap to do now — the first real caller picks a variant off this
  enum.

- **Rule B2 — a `Sourced` reason must name the article or annex it was read
  from.** An article number is the cheapest evidence of a visit and the only kind
  that survives being copied. `Assumed` entries are unconstrained on purpose: an
  entry saying plainly that nobody has read the act is honest, and demanding a
  citation from it would only encourage inventing one.

- **The act-citation gate now reads Rust doc comments, not only schema prose.**
  `//!` module headers and `///` item docs carried act citations that no gate had
  ever checked, **including numeric thresholds** — the same defect class as the
  schema-prose rules, one surface along, and the surface where a number lives
  immediately before it becomes a constant.

  The rule distinguishes naming an act from attributing a quantity to one.
  Naming is free: *"carried forward from Directive 2006/66/EC"* is provenance,
  and a gate demanding a source for it would produce noise and then be switched
  off. A doc comment that cites an act **and** states a share, a period in years
  or months, or a calendar date must carry a `COMPLIANCE-PIN` — in either its ✅
  or its ⚠️ PENDING form, because the gate's job is to force the question *where
  did this number come from*, not to pretend a pending answer is a bad one.

  Nineteen files predate the gate and are listed in `UNPINNED_LEGACY`, an
  inventory that may only shrink: a file not listed fails the moment it is
  written, and a listed file that has since gained a pin fails a staleness check
  until it is removed, so the list cannot become a permanent exemption.

- **A tripwire now holds the publication boundary.** The published prose — every
  crate's `src` and README, the root policy documents, `docs/` and this file's
  unreleased section — may not name a particular consumer, cite an internal
  planning scheme, or state commercial or vendor terms. Three manual sweeps each
  missed the shape the next one found, because each grepped for what the last had
  matched; a test over the whole surface, on every change, does not depend on
  that. It reads whole lines rather than comments alone, since the worst finding
  so far was in a runtime error string.

  The terms are shapes of sentence — definite nouns and their compounds,
  numbered planning labels, commercial phrases — and no repository is named: a
  `dpp-` name that is not one of this workspace's own packages is flagged, so
  every sibling is caught without the list publishing one. A legitimate
  use is exempted in its own file by `BOUNDARY-EXCEPTION(<class>): <reason>`,
  which must state why; the Batteries Regulation's own two-stage recycled-content
  timetable is the standing example. An exception that no longer exempts
  anything fails, and there is no baseline: the nine violations it found on
  landing were reworded, and anything that fails now is new.

- **`dpp_domain::schemas::citation`** — `act_refs` and `cites_article_or_annex`,
  the detectors the schema-prose gate was already built on, moved out of a
  `#[cfg(test)]` module and made public. The doc-comment gate must see
  `dpp-rules`, which `dpp-domain` deliberately does not depend on, so it lives in
  the cross-crate test tier and could not otherwise reach them. Sharing beats
  copying: a second implementation would drift, and the drift would show up as
  one surface being checked to a standard the other is not.

- **Four registry facts moved from guess to observation, and the types now say
  which is which.** There is still no published API specification. What exists
  is the registry's own unauthenticated web client, which ships its endpoints as
  constants, and the Commission's *User Guide for Economic Operators*. Both were
  read on **2026-09-16** and neither is a specification, so every constant below
  records whether it was **observed** or remains **invented** rather than
  presenting a uniform confidence the evidence does not support.

  - **`REGISTRATION_PATH` is `/dpp-registration-requests`.** Observed as
    `submitDppRegistrationRequest` in the web client. The previous
    `/registrations` was invented and is now known to be *wrong* rather than
    merely unverified. `STATUS_PATH_TEMPLATE` and `TRANSFER_PATH_TEMPLATE` are
    published beside it and are still inventions — no constant for either exists
    in the client — and they say so at their own definition.

  - **`IDEMPOTENCY_KEY_HEADER`** — the registry takes an idempotency key as an
    HTTP header, `Idempotency-Key`, on registration and enrolment POSTs. A
    replayed key returns **409** with `subCode`
    `CONFLICT_IDEMPOTENCY_KEY_ALREADY_USED`, and the client keeps the key on
    that response rather than minting a new one: a conflict means *this already
    succeeded*, not *try again differently*.

    `EuRegistryEnvelope::request_id` was documented as that key. It is not, and
    a value carried there de-duplicates nothing. It is kept — minted once and
    replayed unchanged, it lets an outbox recognise its own retries without
    depending on the registry — and its documentation now says whose identifier
    it is.

  - **`SubmissionOutcome`** — `PROCESSING` / `SUCCESS` / `FAILURE`, with
    `SubmissionReceipt` carrying the correlation identifier the registry assigns.
    Deliberately a separate type from `RegistryStatusCode`, which is unchanged:
    one answers *what became of the request I sent*, the other *what became of a
    registered passport*. A submission that fails validation produces **no
    records at all**, so there is nothing for a record status to describe and the
    correlation identifier is the only handle a caller has left.

  - **`RegistryErrorBody`** — `subCode`, `traceId` and a free-text message, the
    two named fields being ones the web client reads. Everything else about the
    body is unknown, so nothing else is modelled.

- **`SubmissionReceipt::registration_identifiers`.** ✅ COMPLIANCE-PIN: IR
  (EU) 2026/1778 **Art. 8(8)** — *"the registry shall generate and store a unique
  and persistent registration identifier as part of the registration data"* — and
  **Art. 8(10)**, which communicates it *"for that specific product … through the
  user interface or the API response"*. Per product, so a hundred passports yield
  a hundred identifiers and a receipt carrying one could not express them.

  🚨 Correlation is **by submission order, and that is ours**: nothing published
  says how the response ties an identifier to a passport, and position is the only
  correspondence the article's text supports without inventing a key. Art. 8(10)
  also sits awkwardly with 8(8) — it communicates the identifier *"upon
  successful submission"* while 8(8) generates it *following successful
  verification*, different moments in an asynchronous flow, and 8(10) cites
  paragraph 9 for what paragraph 8 generates. The field models the later moment,
  because an identifier verification has not yet produced is one the registry
  cannot have sent.

- **`MAX_PRODUCT_IDENTIFIER_CHARS`, and the risk it retires.** The User Guide
  caps the unique product identifier, and `RegistrationPayload::validate` now
  enforces it. The number matters more than the check: **v1.01 (2026-07-28) said
  50 characters; v1.02 (2026-08-24) says 2000.**

  A 50-character cap would have been shorter than any GS1 Digital Link this
  workspace can build — 64 characters for a host, GTIN-14 and a 20-character
  serial — and would have forced the carrier URL shape to change for every
  printed label. That risk is gone, and it is worth being precise about how: the
  constraint was **lifted by the Commission**, not misread here. Nobody has an
  analysis to unwind.

  🚨 **2000 is current, not settled.** It moved by a factor of forty inside a
  month, silently, in a document with no OJ number, no ELI and no consolidation,
  whose only version marker is a line on its first page. The length is counted in
  `char`s rather than bytes, so an internationalised host is not measured as
  longer than the registry counts it.

- **`MAX_PASSPORTS_PER_SUBMISSION` (100) and `MAX_SUBMISSION_BYTES` (1 GiB)**,
  with the rule that governs them: a submission is **all-or-nothing**. The guide
  is explicit — *"if a single DPP has an error, all the DPPs in the same
  submission will be rejected"* — so there is no partial success to reconcile.

  **The batch payload is modelled, by `RegistrationSubmission`** — see the
  Breaking entry on `EuRegistryEnvelope::payload`. These limits were written
  first, and the note here used to say the shape was deliberately left alone
  because no published material describes it. Nothing published describes it
  still: what changed is that a rule applying across a submission, and a cap
  counted in passports, are both unenforceable without a type that can hold
  more than one. The wrapper adds no field of its own and serialises as a bare
  array, so the shape on the wire is the one that was already there.

  Nothing here is breaking: `RegistryValidationError` is `#[non_exhaustive]` and
  gains `ProductIdentifierTooLong`, `RegistryStatusCode` is untouched, and the
  rest is new surface. The one behavioural change is that `validate` now rejects
  an identifier above the cap, which no realistic carrier URL approaches.

- **A passport can be issued as an SD-JWT VC, and a holder can present part of
  it.** `dpp_crypto::sd_jwt` implements the mechanism of **IETF RFC 9901**
  (Selective Disclosure for JSON Web Tokens, Standards Track, November 2025);
  `dpp_vc::sd_jwt_vc` implements the credential profile of
  **draft-ietf-oauth-sd-jwt-vc-19** (31 August 2026), read on 2026-09-16. The
  issuer signs once over salted digests and hands the cleartext to the holder as
  disclosures; the holder forwards the signed token plus whichever disclosures it
  chooses; a third party verifies the subset without the issuing node being
  reachable.

  **No conformance is claimed.** The profile is an Internet-Draft — submitted to
  the IESG, not published — and an Internet-Draft is explicitly not reference
  material. The honest statement is the one above: which documents, read when.

  Nothing existing changes. The per-audience `disclosure_signatures` stay exactly
  as they were, and this is a second door rather than a replacement: the filtered
  read endpoint is for callers who want the node to decide, the credential for
  holders who want to prove something without it.

  **Every non-public claim is concealed, not only the ones some audience is
  currently denied.** A passport's signed views are frozen at publish and
  publishing is one-way, so a field reclassified from public to restricted
  afterwards cannot be withdrawn from a passport already issued — its cleartext
  sits inside a signature that cannot be remade. Under selective disclosure,
  withdrawal costs nothing: stop releasing that disclosure and the signature still
  verifies. That property only exists for claims that were disclosable from the
  start, which is why the classification decides concealment and no audience does.
  The limit, stated plainly: it constrains a party that has not already been given
  the disclosure, not a holder who has.

  **`vct` is a `tag:` URI (RFC 4151)** — `tag:odal-node.io,2026:vct:battery:2.6.0`
  — and deliberately not an HTTPS URL. A published passport is not rewritable and
  has to stay readable for years, so an HTTPS type identifier binds a DNS name
  into an immutable artefact for that whole period; a dereferenceable one puts a
  third party back into every verification, which is the coupling the credential
  exists to remove; and the type is not the issuer's, so minting it per operator
  would make two operators' credentials disagree about what they are. A `tag:`
  URI is collision-resistant as the profile requires, needs no registration
  (unlike a `urn:` NID), and is non-dereferenceable by design. The version
  segment is the passport's stored schema version — the same version that selects
  the disclosure classes a signature was produced under — so the credential names
  the exact ruleset it was issued against.

  **Key discovery is JWT VC Issuer Metadata, not `did:web`.** Clause 2.5 of the
  profile defines two mechanisms — this document, and an inline `x5c` chain — and
  names no DID method at all; `did:` does not occur in the draft. A verifier built
  to the profile will not resolve a DID, so `dpp_vc::sd_jwt_vc::build_issuer_metadata`
  builds the configuration a node serves at `/.well-known/jwt-vc-issuer`, carrying
  the keys by value with the same `kid` the signed token names. The published
  `did:web` document is untouched and still serves the W3C credential path.

  Requirements that are easy to miss are enforced and tested. RFC 9901
  clause 4.2.4.1: *"The Issuer MUST hide the original order of the claims in the
  array"* — digests are sorted, because publishing them in the order the fields
  were walked leaks the source structure from a token that discloses nothing.
  Clause 7.1: a disclosure whose digest matches nothing makes the **whole
  credential** unreadable rather than the claim quietly disappearing, which is
  what makes tampering with a revealed value fail loudly. Clause 4.1: the same
  digest twice is refused, checked against every occurrence rather than against
  whatever survived a map keyed by digest. Clause 9.7: `iss`, `aud`, `exp`,
  `nbf` and `cnf` are never issued as disclosures — a concealable `exp` is one
  the holder can decline to present, and the holder is the party it constrains.

  **A presentation selects disclosures by digest, not by claim name.** One claim
  name can belong to several disclosures — clause 9.3 says so, which is why each
  occurrence is separately salted — so selecting by name would release values
  the holder did not choose, through the door built to prevent exactly that.

  **Verification takes the time to check against**, as the snapshot verifier
  already does, and enforces `exp` and `nbf` when present. Both are optional in
  the profile, so absence means "no bound"; a malformed temporal claim is
  refused rather than ignored, since ignoring one would read as absent and
  absent is the unbounded case.

- **`ProductGroupAccessPolicy::for_passport`** — the policy for a whole passport
  at a schema version: the product group's classes from its schema, plus the
  envelope's. `for_schema_version` reads a product group's schema, so an envelope
  field such as `batchId` is unclassified by it and resolves to the `Public`
  default; filtering a full passport through that policy serves every envelope
  field. Composing the two halves is not a judgement call, and it was already
  being done outside this crate — now that a second caller needs it, it has one
  home.

- **`dpp_crypto::jws::sign_typed`** — `sign` with an optional `typ`
  protected-header parameter, which SD-JWT VC mandates as `dc+sd-jwt`. Threaded
  through the signer rather than added afterwards because the header is
  protected: a parameter added after signing invalidates the signature. `sign`
  delegates to it with `None` and produces exactly the header it always has —
  the protected header is now built with `serde_json` rather than string
  interpolation, so a `typ` containing a quote cannot write extra members into a
  header that is about to be signed. Byte output is unchanged: members serialise
  in lexicographic order, which is the order the literal already used.

### Fixed

- **`cpr-2024-3110` no longer carries a passport date, because the Regulation
  does not give one.** 0.19.0 recorded **8 January 2026** as a `sourced`
  passport date, read from Art. 96, the Regulation's general application date.
  Art. 96 does apply Arts. 75 and 76 from that day, but the provision that says
  when a manufacturer owes a passport is **Art. 22(7)**: *"By 18 months after
  the entry into force of the delegated act referred to in Article 75(1) the
  manufacturer shall make available a digital product passport referred to in
  Article 76"*. Art. 75(1) leaves that delegated act to the Commission and none
  has been adopted, so the date is relative to an act that does not exist yet.
  The record is now `required` with no date, the state `ObligationDate`
  reserves for an act that mandates a passport and has not fixed when; once the
  delegated act is adopted, its entry into force plus 18 months is the sourced
  date. Nothing in the crate gated on the old date, but a consumer reading it
  would have shown a construction passport as owed since January 2026.

  `detergents-2026-405`'s `notes` still called its date assumed and unread,
  although 0.19.0 had flipped it to `sourced`. The notes now cite what the date
  rests on (Art. 21(1), applying from 23 September 2029 under Art. 37) and the
  two limits it does not show: Art. 36(2)'s one-year transition for products
  that meet Regulation (EC) No 648/2004, and Art. 21(10)'s rule that the
  passport's technical implementing act cannot apply earlier than 18 months
  after it enters into force, unless that act sets an earlier date in duly
  justified cases relating to the whole act or certain provisions of it, or on
  its partial repeal or amendment.

- **🚨 The passport's `@context` referenced a remote document it no longer
  needed, and a remote reference is a whole-document failure mode.** A string
  entry in an `@context` array is fetched by the consumer at expansion time. One
  that cannot be fetched does not degrade gracefully: a conforming processor
  raises a remote-context load error and fails the **entire** document, and a
  lenient one drops every term it cannot define. Since the payload uses bare
  keys, either outcome means the `ld+json` door conveys no linked data at all —
  worse than serving plain JSON, because an `@context` is itself a claim that
  the document is semantically resolvable.

  The one entry left was `https://www.w3.org/ns/did/v1`, and it did exactly one
  job here: aliasing `id` to `@id`. That alias is now defined inline, so the
  entry defined nothing a passport uses while keeping the failure mode. Measured
  rather than reasoned about — a full passport expands to the same entry count
  with the context and without it, `@id` intact, and no term here collides with
  anything that document protects. `REMOTE_CONTEXTS` is now empty, and the
  passport context fetches nothing.

  🚨 **Emptying it would have panicked.** The array was built as
  `[REMOTE_CONTEXTS[0], terms]`, so the constant could describe any list except
  the one that removing its last entry produces. It is built from the list now.

  The constant stays rather than disappearing: an empty list is a statement —
  *this document fetches nothing* — and it is what the test pins. A new test
  holds that property directly, because the existing
  `every_remote_context_is_verified_resolvable` now passes over an empty set and
  a check over nothing says nothing.

- **🚨 Nothing tested that a revoked key leaves the SD-JWT VC issuer metadata.**
  With both of `build_issuer_metadata`'s revocation filters deleted, every test
  in `dpp-vc` and the cross-crate tier still passed. Three tests now hold it: a
  compromise rotation drops the revoked key and serves its replacement alone,
  an ordinary rotation keeps the old key so earlier credentials still verify,
  and a revoked **current** key is withheld. No store call can produce that
  last state, so the filtering moved into a private function over the key
  records rather than into a test hook on a published crypto crate.

- **The SD-JWT mechanism is now checked against RFC 9901 rather than only
  against itself.** Every earlier test issued and verified with the same code,
  so hashing the decoded bytes instead of the encoded string, or using the wrong
  base64 alphabet, would have passed all of them. The clause 4.2.1 example
  disclosure now hashes to the digest clause 4.2.3 publishes. All four of the
  RFC's encodings of that one claim read the same and hash apart, and this
  encoder produces the RFC's compact form byte for byte. Nothing had to change:
  the implementation was right, and now there is evidence of it.

- **An issued SD-JWT VC cannot be withdrawn, and the module now says so.**
  draft-ietf-oauth-sd-jwt-vc-19 clause 2.2.2.3 registers an optional `status`
  claim and clause 2.4 has a verifier check it when present. Issuance sets no
  `status` and no `exp`, so a credential verifies until its key is revoked,
  whatever becomes of the passport. This was undocumented, beside a list headed
  *deliberately absent* that it did not belong in, because nobody decided it.

- **🚨 Thirty of a passport's thirty-seven keys were dropped on JSON-LD
  expansion, and two terms named keys that do not exist.** A JSON-LD
  term is reachable only at the position its key occupies: a key with no term
  is dropped, taking everything inside it, and a term whose key does not exist
  defines nothing. The context had both faults at once, in the same object.

  Six keys carried a term, and a seventh — `id` — survived only because the
  remote DID context happens to alias it to `@id`. Measured against a JSON-LD
  processor, a passport of thirty-seven keys expanded to **seven** entries: it
  dropped its product name, its manufacturer, its materials, its compliance
  instruments, its seal and **both of its signatures**. A semantic view that
  conveyed almost nothing about the product. It now expands to every one of
  them, and `every_passport_wire_key_has_a_term` holds that as the envelope
  grows — the term table and the envelope's key list are two lists in two
  crates, and nothing compared them until now. 🚨 That gap was live while this
  was open: `carrierSerial` joined the envelope, no term followed it, and every
  gate stayed green.

  The two inert terms were `passportId`, where the emitted key is `id`, and
  `jws`, where the emitted keys are `jwsSignature` and `publicJwsSignature`.
  The second is the sharper one: the only term in the map aimed at the proof
  itself matched nothing, while both real signature keys expanded to nothing.

  Every emitted key now has a term. `id` aliases the `@id` keyword rather than
  a `dpp:` IRI, so the passport names itself without depending on someone
  else's document keeping its shape.

  🚨 `productGroup` expanded to `dpp:product_group`, the one IRI here that
  disagreed with its own key. It is **corrected, not preserved**. An IRI is a
  term's identity, so this changes what that term means — which is affordable
  exactly once, because there are no passports in the field to mean anything
  different to. Preserving it would have bought compatibility with nobody at
  the cost of a permanent inconsistency in a published vocabulary.

  **The expanded form of every passport changes**, which is the point — keys
  that silently vanished now carry IRIs. No Rust signature changes.

  🚨 The term map is now a table (`PASSPORT_TERMS`) rather than a literal,
  because its *completeness* is the property that matters and a literal is not
  something a test can compare against a struct. A new test reads `Passport`'s
  own source — not a fixture, since fifteen fields are `skip_serializing_if`
  and a fixture that left one `None` would prove nothing about it — and
  asserts both directions: every emitted key has a term, and every term names
  an emitted key. Watched to fail both ways.


- **🚨 A credential's expanded form carried no product identity at all.** The
  JSON-LD context defined `gtin` at the top level, which is where the key sat
  before the identifier migration. When the identifier moved under
  `productIdentifier`, that node had no term of its own — and an undefined term
  is dropped on expansion, taking everything inside it. Measured against a
  JSON-LD processor:

  ```
  old shape      productGroupData -> {"https://ref.gs1.org/voc/gtin": [{"@value": "09506000134352"}]}
  current shape  productGroupData -> {}
  ```

  So the one deliberately evidence-backed term in the whole context — GS1's
  `gtin`, whose provenance record `dpp-vocab` carries — had become unreachable,
  and a consumer doing semantic processing received a passport that identified
  nothing.

  `productIdentifier` now carries a **scoped** context defining `scheme`,
  `gtin`, `url` and `did`, so all three EN 18219 schemes survive expansion.
  Scoped rather than global on purpose: `scheme` is also a facility-snapshot
  field, and one global term would give a GLN scheme the product identifier's
  meaning. Requires `"@version": 1.1`, without which a processor treats an
  inner `@context` as an error rather than a scope.

  🚨 The existing `the_passport_vocabulary_is_inlined` test asserted `gtin` at
  the **top level** and passed throughout — an assertion at the position a key
  used to occupy cannot notice the key moving. It now checks the term where the
  key is.

- **Every passport carries its product identifier into the AAS, not just the
  ones with a typed mapper.** Two of the four product-group mappers emitted
  `productIdentifier` into their own submodel and two did not, and the **eight**
  catalogued groups with no typed mapper emitted it nowhere at all — so whether
  a passport's identity travelled with it depended on which product group it
  was. It is now emitted once from `ProductIdentification`, the submodel every
  passport gets, and removed from the two mappers that duplicated it.

  `productIdentifierKind` travels beside it: `as_str()` alone flattens a GTIN
  and a DID into one slot with nothing saying which scheme issued either.

  🚨 The clearest case was `unsold-goods`, whose committed AAS Environment
  asserted `gtin=09506000134352` for a disclosure that covers a financial year
  and **identifies no product at all**. That fabricated GTIN is gone.

  Absent for two different reasons the emitter must tell apart: an unsold-goods
  report has no identifier by law, and an unmodelled product group is reduced to
  its discriminant before any mapper runs. Neither is unwrapped.

- **`ProductIdentifier::value_kind` and `is_uri`** name what an identifier's
  value *is* and whether it is already a URI. Both were previously derivable
  only by matching the enum, which `#[non_exhaustive]` makes impossible to do
  exhaustively from another crate — so every consumer needed a wildcard arm, and
  a wildcard that produced a label would name an unmapped scheme as though it
  had been mapped. A test holds `value_kind` against `dpp-registry`'s published
  `SCHEME_*` constants.

- **`Granularity::describes_a_type`**, for the same reason: the enum is
  `#[non_exhaustive]`, and the question "is this a specification or a
  manufactured thing" should not be answered by a wildcard in a projection.

- **🚨 Three plugins declared themselves satisfied with input their own schema
  would refuse.** A plugin's `validate_input` is what produces the compliance
  determination, and three of them checked fewer fields than the schema makes
  top-level `required`:

  - **battery** never checked `batteryType`, and that field is not one among
    several — it selects which obligations apply. Art. 8(2) does not reach LMT
    batteries and the Art. 8(4) second-life carve-out turns on status, so the
    determination was being computed against the wrong instrument. The plugin
    read the field back as `unwrap_or("")`, which made an absent category look
    like a category no rule matches, so the Annex XIII mandatory-content check
    emitted nothing rather than failing.
  - **textile** never checked `productIdentifier`. It is the one plugin that
    never called `require_gtin`, so when every other plugin's call had to be
    replaced it had nothing to replace — it came through the identifier
    migration clean by accident, and the same accident left it the only plugin
    checking no identifier at all.
  - **unsold-goods** (served by the textile crate, dispatched on the in-payload
    discriminant) checked neither `entity` nor `financialYear`, so a disclosure
    naming no discloser and no reporting period passed. Found only by writing
    the gate below.

  Schema validation runs separately at publish, so none of these was an open
  door. They were the two checks disagreeing, with the plugin being the one that
  decides.

  🚨 **The fixtures were invalid too, which is most of why this was invisible.**
  `valid_battery()` and nine other battery test records carried no
  `batteryType`, and the textile fixture carried no `productIdentifier` — every
  test in both crates ran against records their own schemas would refuse. Two
  battery tests asserted `warnings.is_empty()` and passed *because* the absent
  category made the Annex XIII content check inert; both are now narrowed to the
  rule they are actually about.

- **The Art. 1(3) battery categories have one home, `dpp-rules`.** The closed
  five-value enumeration is stated in the battery JSON schema's `enum`, in
  `dpp_domain`'s `BatteryType` serde tags, and — to validate it at the plugin
  tier — would have been written a third time. Two of those three cannot see
  each other: the plugins are excluded from the workspace and reach `dpp-rules`,
  never `dpp-domain`. `dpp_rules::batteries::category::BATTERY_TYPES` states it
  once, and a test holds all three against each other. `"sli"` is deliberately
  **not** a member: `passport_content` accepts it as an alias when answering
  questions about a category, which is tolerance on the read path and not a
  value a passport may carry.

- **🚨 The Wasm product group plugins still required a `gtin` the schemas had
  stopped carrying, and the compliance determination silently stopped being
  made.** The EN 18219 identifier work moved every product group's schema from a
  bare top-level `gtin` to a `productIdentifier` object, and migrated the Rust
  types, the catalog and the stored-data lens with it. **No file under
  `plugins/` was touched.** Nine of the ten plugins went on calling
  `require_gtin("gtin")`, which reads a flat top-level key, so fed a current
  record they answered *"gtin is required"* — against data whose GTIN was
  present the whole time, one level down inside `productIdentifier`.

  The failure was silent rather than loud, which is the part worth keeping. Both
  consumers of a determination discard the error: the publish-time compliance
  gate reads `&& let Ok(determination) = …compute(…)`, so an `Err` makes the
  whole condition false and **the gate that blocks a passport carrying binding
  violations simply does not fire**. Passports published; nothing was evaluated.

  Five gates were in a position to catch it and none did. `plugins/*` are
  excluded from the workspace, so `cargo check --workspace` never compiled them
  against the new shape. Their own tests passed because their fixtures still
  carried `"gtin": "12345678901231"` — a test pinned to a shape that no longer
  ships, the same defect class as the stale schema literal fixed earlier in this
  release. The catalog↔schema parity test compares those two records to each
  other and never asks what a plugin requires. Every plugin's declared
  `schema_version_range` was stale, but that is dead metadata: the host calls
  `check_compatibility(…, None, …)`, and `None` skips the schema check entirely.

  Each plugin now calls `require_product_identifier("productIdentifier")`, and
  the ten stale version ranges are bumped to the versions their product groups
  actually serve.

- **Two `CITED_NOT_MODELLED` reasons asserted things the Official Journal does
  not say.** The inventory's reasons are what make it reviewable rather than a
  suppression list, and `CitationBasis` already distinguished a reason read
  against the OJ from one written from recall. What had not happened was the
  reading. All four flagged entries are now verified:

  - **`32004R0648`** — the repeal sentence is Regulation (EU) 2026/405 **Art.
    35**, not Art. 36, and the grandfathering is a *different* article, Art. 36,
    not "the same article". The date, 23 September 2029, was right. 🚨 This entry
    was marked `Sourced` while carrying a wrong article number, which is the
    exact failure the marker exists to prevent.
  - **`32024R1252`** — recorded as an act that "does not govern disclosure".
    **False.** Art. 28 requires a label, a data carrier and a unique product
    identifier giving access to each permanent magnet's weight, location and
    chemical composition; Art. 28(6) says that where a product passport is
    required under another Union act, that information *"shall be included in
    that product passport"*; Art. 29 requires a recycled-content share published
    on a free-access website. The act is a passport-content instrument, not a
    list of materials.

    Both duties are narrower than they read, and the inventory reason now says
    so. Art. 28 binds an exhaustive list of products — MRI devices, wind energy
    generators, industrial robots, motor vehicles, light means of transport,
    cooling generators, heat pumps, electric motors including where integrated,
    washing machines, tumble driers, microwaves, vacuum cleaners, dishwashers —
    and **none of the product groups modelled here is among them**. It applies
    two years after an implementing act due 24 November 2026, and from 24 May
    2029 for MRI devices, motor vehicles and category-L vehicles. Art. 29 is
    narrower again: only those products, only magnet types (i) to (iii), and only
    where the magnets' total weight exceeds 0,2 kg — a threshold that is Art.
    29's, not Art. 28's — from 24 May 2027 or two years after its delegated act,
    whichever is later. Art. 28(8) lets Union harmonisation legislation displace
    Art. 28 for a listed product, so the answer is per product group.
  - **`32009R0661`** and **`32009R1222`** — read and confirmed accurate,
    including the Annex I Part C quotation and the 1 May 2021 repeal date.

  No shipped schema description carried the false claim, so no erratum is owed:
  the published prose sources only the *list* of critical materials, which
  Annexes I and II do supply.

- **A blank identifier passed validation under any scheme the validator did not
  know.** `validate_operator_scheme` returned `true` for `"did"` and for every
  unrecognised scheme **without looking at the value**, so an empty or
  whitespace-only identifier was accepted and would have been submitted as though
  it identified someone.

  🚨 **Whether an absent value was caught at all depended on the scheme.** An
  empty operator identifier failed under `"vat"` only because
  `has_country_prefix` happens to reject one; under `"did"` it sailed through.
  That is why the same defect had to be found and patched three times at call
  sites — on `ServiceProviderReference`, then on
  `RegistrationRequest::from_published_passport` — before being fixed at the
  validator every one of them leans on.

  All four identifier types shared the shape and all four are fixed:
  `OperatorIdentifier` (before the per-scheme match, so it holds for schemes
  added later), `ProductIdentifier` (which checked only when the scheme was
  `"gtin"`), `FacilityIdentifier` (country and GLN only), and
  `ProductItemIdentifier` — the one that already required both fields, and
  checked `is_empty` rather than trimming, so `" "` passed.

  Not verifying a scheme's *structure* must not also mean not noticing there is
  no value. An unchecked scheme with a stated value still passes: the fix
  requires a value, it does not start verifying schemes nobody has taught the
  validator about.

- **Every Decision cited in prose resolved to a Regulation's CELEX.**
  `schemas::citation` chose between two act types, Directive and Regulation, with
  no third branch — so *Commission Implementing Decision (EU) 2026/1736* became
  `32026R1736` and *(EU) 2015/1506* became `32015R1506`. Both are cited in this
  workspace today, and both CELEXes point at a different act or at nothing.

  The failure was silent in the safe direction and loud in the wrong one: a
  Decision in schema prose trips the gate as unknown, which is recoverable, but
  quieting it by inventorying the derived CELEX would have recorded a wrong
  identifier permanently. The gate exists so citations are checkable against
  primary sources, and a wrong CELEX is the thing it is meant to prevent.

  The act type is now taken from whichever of "directive", "regulation",
  "decision" and "recommendation" sits nearest the number. The trailing `/EU`
  `/EC` form is a fallback rather than the primary signal, because **Decisions
  carry it too** — `Commission Decision 2011/833/EU` is `32011D0833`, and the old
  rule read the form as proof of a Directive. `Recommendation` is wired although
  nothing cites one: the cost of a missing arm is a wrong CELEX, not a failure,
  so fixing only the instance would leave the defect.

- **`battery` had no lens chain between v2.0.0 and v2.4.0.** Four consecutive
  hops were simply absent. Nothing failed, because all four versions sit in
  `schema_compat.rs`'s expected refusals and refuse at 2.4.0 → 2.5.0 anyway — the
  missing chain and the documented refusal produced the same outcome, so the hole
  hid behind the exemption, and the comment recording *why* those versions refuse
  described a mechanism that only two of the six ever reached.

  All four hops add optional fields only: `required` is byte-identical across
  v2.0.0–v2.4.0, and `batteryType` is the single addition at v2.5.0. Each is
  registered with what its version changed and why nothing needs deriving.

  **A completed chain changes one answer.** `upcast_toward` on a v1.0.0 battery
  record used to stop at v2.0.0 and say nothing about why; it now walks to v2.4.0
  and meets the `batteryType` refusal, which is the real reason such a record
  cannot reach the current schema. No stored document changes status — the
  expected-refusal set is unchanged — but the refusal now names the mandate
  instead of a partial view naming nothing.

- **The compatibility gate checked the last link, not the chain.**
  `every_frozen_document_still_reads_through_from_stored` asks only whether a
  stored document reaches the *current* version, which a complete chain and a
  record that happens to survive the jump both answer "yes". So a hop missing
  from the middle stayed invisible until a later version made the final hop
  mandatory — three have been found that way after the fact, `electronics`
  1.0.0→1.1.0 and 1.2.0→1.3.0 and the battery gap above.

  A new test walks every consecutive version pair and requires each to **arrive
  or refuse**. The third outcome — `Ok`, having silently stopped where it
  started, which is what best-effort upcasting returns for a gap — now fails.
  Distinguishing `NoPath` from a lens that ran and declined is the whole of it:
  the first draft accepted any error and passed against the very gaps it was
  written for.

- **Salt uniqueness under RFC 9901 clause 9.3 is now a property, not a sample.**
  Three tests pinned it — within a credential, across two issuances, and for one
  claim name at two paths — each over one fixed object of five claims. None could
  see uniqueness failing at a claim count nobody wrote a fixture for, or a salt
  repeating on a fourth issuance rather than a second, which is what a
  correlation leak looks like in the field: rare, and invisible to any example
  chosen in advance. Arbitrary claim sets are now issued repeatedly with every
  salt held in one set, and the test was checked against a stubbed-out CSPRNG to
  confirm it fails when salts repeat.

- **The `electronics` catalog entry declared four of its five schema versions.**
  `v1.3.0` was embedded, validated against and reachable by a lens, but absent
  from `product-groups/electronics.json` — so `ProductGroupDescriptor`, which is
  what a caller asks *"which versions exist"*, silently omitted it. The catalog
  ↔ registry parity test could not see this: it asserted that every version the
  catalog declares is embedded, and that direction held. It now asserts the
  reverse as well, so an embedded schema the catalog forgets fails the suite.

  Both manifests whose `currentSchemaVersion` moved also still described the
  superseded version as "(current)" in their `notes`.

- **Every schema version added in this release announced its predecessor's
  version in `$id` and `title`.** A new version is written by copying the one
  before it, and eleven landed with the header unchanged. `$id` is the schema's
  identity to anything that resolves or caches by it, so a v1.2.0 document
  claiming to be v1.1.0 is not a typo, it is a different schema under the same
  name. Corrected, and a test now walks the embedded table asserting each
  schema's `$id` and `title` carry its own version.

- **`CertificateRef::is_eu_recognised_profile` no longer answers `true` for a
  reference carrying nothing.** It was `matches!(self, ChainWithThumbprint { .. })`
  — the variant and nothing else — so
  `ChainWithThumbprint { chain: vec![], thumbprint: String::new() }` was reported
  as the format a Member State public sector body is obliged to recognise.

  `chain_of_der` cannot build such a value, but the variant's fields are public,
  so any caller can. Both legs the method documents are **presence**
  requirements — Commission Implementing Regulation (EU) 2026/248 Annex I says
  `x5c` *"shall be present"*, and TS 119 182-1 Table 1 gives the digest
  reference cardinality 1 — and a parameter that is present and empty satisfies
  neither. A compliance caller could accept a header identifying no certificate
  at all.

  `JadesHeader::to_json_bytes` now refuses an empty `x5t#S256` as well, with a new
  `JadesError::EmptyThumbprint`; it already refused an empty `x5c`. Without it
  the predicate and the serialiser disagreed — the first saying the reference
  was not conformant, the second writing the header anyway.

  🚨 **Still not checked, deliberately and now pinned by a test:** whether
  `thumbprint` is the digest of `chain[0]`. That is whether the reference is
  *correct*, where this method's scope is whether the format is *present* —
  answering it needs the DER to hash, which a predicate on the header does not
  have. `a_thumbprint_that_does_not_match_the_chain_is_still_accepted_and_this_is_the_boundary`
  fails if that ever changes, so the boundary is recorded rather than assumed.

  Found by the same pre-release audit as the three fixes above, and separated
  from them because it moves a compliance predicate rather than closing a bug.

- **Three defects found by reading the release diff, none of which had shipped.**
  All three were in work already merged for this release and were caught by a
  single review pass over `main` against `v0.20.0` — the twelve pull requests in
  between had gone in unreviewed.

  - **A conflicting placing date no longer exempts a battery from the
    mandatory-content gate.** `art_77_1_exempts_this_record` read
    `envelope.or(product_group)` on the grounds that `validate` already refuses
    a record whose two placing dates disagree. `transition_to` never calls
    `validate` — it calls `check_mandatory_content` directly — so a pre-2027
    envelope date beside a later battery date answered `NotYetBinding` and the
    content gate was skipped. An exemption obtained by the record contradicting
    itself. Disagreement is now non-exempt in either direction, and the record
    is still refused by `validate` wherever that runs.

  - **`find_superseding_head` accepts a chain of exactly `MAX_SUCCESSION_HOPS`
    hops.** The loop followed the full cap and then reported the chain as
    *longer than* the cap without ever asking whether the record it landed on
    had a successor, so the longest permitted chain resolved to an error and the
    caller lost a head that exists. One inclusive probe tells "at the cap" from
    "past it".

  - **The frozen fixture for electronics v1.3.0 now carries the shape v1.3.0
    added.** `repairabilityIndexInputs` and `indexScopeExclusion` are the whole
    content of that version, both optional, and `just freeze-schema-fixtures`
    writes only required fields — so the fixture was byte-identical to v1.2.0's
    and the compat check could not have caught a rename or retype of either. It
    now holds a populated inputs block, `foldingMechanism` included in all three
    part-level parameters, and one exclusion value. Renaming either key in the
    schema now fails `every_frozen_fixture_validates_against_its_own_schema`;
    before, it passed.

- **The mandatory-content gate now asks whether Art. 77(1) reaches the record
  before asking what the record must contain.** `Passport::check_mandatory_content`
  read the battery type and nothing else, so it demanded the full 38-data-point
  industrial content list of *every* industrial battery — including one at or
  below 2 kWh, which Art. 77(1) of Regulation (EU) 2023/1542 does not reach
  ("each industrial battery with a capacity **greater than** 2 kWh"), and one
  placed on the market before 18 February 2027, which it does not reach either.
  `dpp_rules::batteries::passport_scope` has answered that question since 0.20.0
  and the gate did not consult it.

  *(Behaviour change, not an API change: a record the article exempts now
  publishes where it was previously refused. Nothing stops compiling. A caller
  that wants the old, unconditional answer — holding a **voluntary** passport to
  its category's content anyway — calls `check_category_content`, below.)*

  Three cases deliberately do **not** exempt, because each is a way a statutory
  gate could switch itself off in silence: an industrial battery that states no
  capacity (`PassportScope::CapacityUnknown` is not an exemption and says so in
  its own documentation), a record that states no placing date (a draft for a
  product not yet on the market has none, and reading that as "before 2027"
  would exempt every draft), and any `PassportScope` variant added later, which
  falls to a catch-all that gates.

- **`dpp-rules::electronics::spare_parts` no longer asserts periods nobody
  read.** Its module header carried a table of minimum spare-parts availability
  periods — "10 years", "7–10 years" — attributed to Regulations (EU) 2019/2022,
  2019/2019 and 2019/2021, with an "(in force)" column beside each. **None of
  those three acts has been read against its Official Journal text.**

  The table is removed rather than annotated. The module's own note said what
  would have happened next — implement `validate_spare_parts_period(years,
  category)` *"using the category-keyed minimum periods above"* — so the numbers
  would have become live thresholds at that moment, sourced from a doc comment
  nobody verified, in a crate whose releases cannot be unpublished. A placeholder
  is allowed to say *we have not established this*; it is not allowed to assert a
  number and a source it has not read. What remains states which acts are the
  ones to read and marks itself `COMPLIANCE-PIN PENDING`.

- **The citation inventory now records whether its reasons were read, and three
  of them have been.** `CITED_NOT_MODELLED` lists acts that schema prose cites
  and no instrument binding models, each with a written reason. **A reason is a
  claim**, and several make substantive assertions — a repeal date, an annex
  part, the absence of an obligation across a whole regulation. Nothing
  distinguished a reason verified against the Official Journal from one written
  from recall, and they read identically either way.

  Each entry now carries a `CitationBasis` of `Sourced` or `Assumed`, reusing the
  vocabulary `ParameterBasis`, `RetentionBasis` and `DateBasis` already use in
  this workspace rather than a marker convention only one rule would understand.
  **The default runs the opposite way to `ParameterBasis`**, deliberately: that
  type defaults to `Sourced` because treating law as ours silently replaces a
  legal threshold, whereas marking an *unread* reason `Sourced` asserts a visit
  to the text that never happened, invisibly. So an entry is `Assumed` until
  someone has been to the act.

  Verified and moved to `Sourced`, each now quoting the article it was read from:

  - **`32009R1222`** — Regulation (EU) 2020/740 **Art. 17**: *"Regulation (EC) No
    1222/2009 is repealed with effect from 1 May 2021."* The date the inventory
    asserted is right, and the article also directs that references to the
    repealed act be read against the correlation table in Annex VIII.
  - **`32004R0648`** — Regulation (EU) 2026/405 **Art. 35**, repealing it with
    effect from 23 September 2029, with the transition in the *next* article,
    Art. 36. The reason now also carries the grandfathering window to 23
    September 2030, which the bare word "repealed" overstated. 🚨 This entry
    named Art. 36 for both when it was written, and was marked as read against
    the Official Journal while doing so; the entry above is what caught it.
  - **`32009R0661`** — 2020/740's own **Annex I Part C** names it as the source
    of the tyre noise limit values, confirming both the annex part and the act.

  **`32024R1252` (the Critical Raw Materials Act) was left `Assumed` here**, its
  reason saying so plainly instead of stating the conclusion: a negative claim
  across a whole regulation is the hardest kind to hold, and the text had not
  been read. It has been read since, within this same release — see the entry
  above — and the claim did not survive: Art. 28 and Art. 29 do govern
  disclosure, and the entry is now `Sourced`. It is also the one that **ships**,
  in every battery and electronics schema description naming the act.

## [0.20.0] - 2026-09-13

### Breaking

- **Three more breaks were filed as additions.** Same mismatch the
  `ProductGroupPayload` entry below records, found the same way — `just semver`
  against the CHANGELOG, per step 3 of `docs/governance/RELEASE.md`. That entry
  called its own discovery a one-off; it was not. Recorded here with the
  reasoning left where it was written, under **Added**.

  - **`Passport` gained `life_status`.**
    *(Breaking: `life_status: Option<LifeStatus>` has no default in a struct
    literal, so every construction site must name it. On the wire it is
    `lifeStatus`, optional in both directions, and classified
    `Disclosure::Individual`. Migration: add the field; `None` is correct for a
    record that has never had a life-status transition.)*
    Filed under **Added** as *"Product-life status had nowhere to live"*, which
    is the right description of the feature and the wrong section for its cost.

  - **`CalculationReceipt` gained two required fields and lost both its
    constructors.**
    *(Breaking: `ruleset_content_sha256` and `bundle_content_sha256` are
    required fields, and `CalculationReceipt::new` and
    `CalculationReceipt::with_bundle_version` are gone. Migration: build receipts
    through `CalculationReceipt::for_ruleset`, which reads the provenance and the
    parameter hash from one object — that is the point of the change, since a
    receipt must not be able to name a bundle while its hash describes the
    baseline.)*
    The reasoning is under **Added**, at *"The signed ruleset-bundle channel had
    nothing on the other end"* and *"Nothing distinguished a threshold taken from
    the Official Journal from one this project invented"*.

  - **`Ruleset` gained a required method, `parameters()`.**
    *(Breaking: no default implementation and the trait is not sealed, so any
    `Ruleset` implemented outside this crate stops compiling. Migration: return
    the same statics the ruleset actually computes with, rather than restating
    their values — the two drift otherwise and the receipt then describes numbers
    that were never used.)*
    Deliberately required rather than defaulted, and the method's own doc says
    why: `parameter_basis` can default safely because forgetting it
    over-protects, while forgetting this one would hollow out every receipt that
    hashes over it. That argument is sound and it is exactly what makes the
    change breaking — which is what went unrecorded.

- **An item-level passport could not state which item it was.**
  *(Breaking: `Passport` gains `serial_number: Option<String>`, so every struct
  literal must name it. On the wire it is `serialNumber`, optional in both
  directions — a passport stored before this field reads back with `None`, and a
  `None` is omitted rather than serialised as `null`.)*

  `Granularity::Item` — "one passport per physical unit" — was modelled and
  carried on `Passport`, while nothing on the record could say *which* unit.

  **The carrier's serial was never a substitute.** A GS1 Digital Link carrier is
  `/01/{gtin}/21/{serial}` and AI 21 *is* the serial number, but the value there
  is derived from the passport's own UUID by `dpp_digital_link::short_serial`,
  which hex-encodes the random tail of the UUIDv7 to fit GS1's 20-character cap.
  That derivation is deliberate and stays — it was moved off the *leading* bytes
  in 0.11.0 because a UUIDv7 opens with a millisecond timestamp, so the old
  serial sorted in creation order and its first twelve hex characters decoded to
  the passport's creation instant, through the printed label.

  Opaque-by-design is the point, and it is why it cannot serve here: it
  identifies the **record**, not the product. It is not the serial stamped on the
  unit, not the serial in the manufacturer's ERP, and nothing reconciles the two.
  An item-level passport that cannot state the manufacturer's serial cannot be
  matched back to the object by anyone holding it.

  **The carrier does not adopt the new value**, and
  `an_item_serial_does_not_change_the_carrier` asserts it by construction rather
  than trusting prose. The resolver is GTIN-keyed and ignores AI 21 entirely, so
  the switch would buy nothing, and a real per-unit serial in a public URL
  reintroduces exactly the printed-label disclosure 0.11.0 removed.

  **Classified `Restricted`, deliberately not `Individual`.** The tempting read
  is that a per-unit serial is Annex XIII point 4 data. But that class is
  *"legitimate interest only, and explicitly **not** authorities"*, and a market
  surveillance authority holding a unit must be able to identify it — so
  `Individual` would break the case the field exists for. `Restricted` reaches
  both non-public audiences and keeps the serial off the anonymous view, which is
  also how `batchId`, the level-up analogue, is classified.

  In `PROTECTED_PATCH_FIELDS` for the matching reason: re-pointing a published,
  signed record at a different physical object is an identity change, not a
  content correction, and identity changes go through supersession here.

  **`Granularity::Item` does not make it required.** `granularity` is an ESPR
  Art. 9(2)(d) delegated-act decision and no adopted act has fixed a level for
  any product group we carry, so a publish-time requirement would enforce a rule
  no act has made. Advisory until one does.

  **Migration.** Add `serial_number` to any `Passport` literal; `None` is correct
  for every model- and batch-level record.

- **The manufacturer's contact details were two fields short of ESPR
  Art. 27(6).**
  *(Breaking: `ManufacturerInfo` gains `registered_trade_name:
  Option<String>` and `electronic_address: Option<String>`, so every struct
  literal must name them. On the wire they are `registeredTradeName` and
  `electronicAddress`, optional in both directions — a document written before
  them reads back with `None`, and a `None` is omitted rather than serialised as
  `null`.)*

  Art. 27(6) names four elements — *"name, registered trade name or registered
  trade mark, postal address at which, and electronic means of communication
  through which, they can be contacted"* — and puts them **on the public part of
  the digital product passport**. Two of the four had no field.

  This is not a conditional Annex III entry. Most of Annex III lists what a
  delegated act *may* specify for a product group; Art. 27(6) is a direct duty on
  the manufacturer for any product a delegated act covers, and the act's only
  role is the "where applicable" of whether the product has a passport at all.
  It was the strongest data-content claim in the Regulation on this type, and
  the one satisfied least.

  - **`registered_trade_name`** — `name` was one string doing duty for the legal
    name and the trading name, which routinely differ, and which the provision
    names separately. A consumer holding the product sees the trading one, and a
    single field cannot say which it holds.
  - **`electronic_address`** — `did_web_url` is **not** this. A DID document
    resolves keys; nothing in it is required to be a mailbox or a form, so it is
    not a channel through which a person can be contacted. Reading it as one
    satisfies the article on paper and not in fact.

  Both are `Public` and stay that way. `manufacturer` carries no entry in
  `PASSPORT_FIELD_DISCLOSURE`, so it and its nested keys default to public —
  which for these two is the requirement rather than an oversight, since
  Art. 27(6)(a) is specifically about the public part.
  `the_public_view_keeps_the_contact_details` pins it, so a later pass
  classifying nested keys "for safety" fails instead of quietly breaking the
  obligation.

  The field **names** are lifted from `ResponsibleOperator`, which already
  carries this same four-element floor — it appears identically in ESPR
  Art. 29(3) (importer), Art. 4(4) of Regulation (EU) 2019/1020 and Art. 16(3)
  of Regulation (EU) 2023/988. A shared *type* was considered and not taken: the
  two records differ in what else they carry and in which fields are required, so
  one type would be fitted to a single consumer and speculatively shaped for the
  others.

  **Still not enforceable, and stated so rather than implied away.** Art. 27(6)
  closes with *"The address shall indicate a single point where the manufacturer
  can be contacted."* `address` is a free string, and a structured one could not
  check it either — "single point" is a property of the content, not the shape.

  **Migration.** Add both fields to any `ManufacturerInfo` literal. `None` is
  correct wherever the legal name is the trading name and no electronic contact
  is recorded.

- **The instrument catalog tracked whether an act was adopted, never whether it
  is still law.**
  *(Breaking: `Instrument` gains a field `currency: Option<CurrencyCheck>`, so
  every struct literal must name it. On the wire it is `currency`, optional in
  both directions — a manifest written before this field reads back with `None`,
  and a `None` is omitted rather than serialised as `null`.)*

  `InstrumentStatus` is `Adopted | Proposed | Anticipated` — a **legislative
  progress** axis, answering *"does a text exist that can be cited by CELEX?"*.
  Nothing answered *"is that text still the law?"*. An act adopted and later
  repealed stayed `Adopted` for ever, and `has_citable_text()` kept returning
  true for it.

  The failure this prevents has already happened once here, outside this
  catalog: an act was cited as current on the day it proved to have been
  repealed seven months earlier. Nothing in the Official Journal PDF, the
  filename or the CELEX number changes when an act is repealed. The **more
  common** variant is worse, because the citation still resolves — an act in
  force but amended, cited from its pre-amendment text, where the article
  numbers are real and no longer say what they said.

  Two facts are now recorded, neither derivable from what was stored:

  - **`CurrencyState`** — `InForce` · `Consolidated { asOf }` ·
    `Repealed { by, on }`, internally tagged on `state`.
  - **`checkedOn`** — an ISO-8601 date, because a status is a claim with a date
    on it. A currency field alone decays silently: a check made two years ago
    reads exactly like one made this morning, and there is no way to ask what
    has not been looked at.

  `Consolidated` deliberately does **not** separate an amendment from a
  corrigendum. It is the state EUR-Lex expresses by generating a consolidated
  text, and the consequence for a citer is identical either way. Regulation (EU)
  2024/1781 is the worked example: its consolidation's provenance line reads
  `02024R1781 -- EN -- 28.06.2024 -- 000.001` under the heading *"Corrected
  by:"* — consolidation number `000`, so no amendment has been folded in at all.
  It is a corrigendum, and it still moves the text a reader must quote. A model
  that recorded only amendments would call that act unchanged and send the
  reader to the superseded version.

  `asOf` carries the **consolidated CELEX** (`02023R1542-20260813`) rather than
  a bare date, because that identifier is what someone needs in order to fetch
  the right text — and getting it wrong is silent: EUR-Lex does not answer 404
  for a consolidation that was never generated, it answers with the published
  original. `a_consolidated_citation_names_a_consolidation_of_its_own_act`
  checks the identifier is a consolidation of the act it hangs off, since a
  transposed digit names a real consolidation of a *different* regulation, which
  resolves and reads authoritatively.

  **`has_citable_text()` is deliberately unchanged.** A repealed act still has a
  citable text — that is what makes it quotable for history — and the method's
  callers are provenance checks asserting that an adopted instrument names the
  act it was read from. Narrowing it would fail those checks on precisely the
  records that most need a CELEX against them. The separate question gets a
  separate method, `Instrument::is_current_law`, which also **fails closed**: an
  adopted act with no recorded check answers `false`, on the same reasoning that
  makes an unmarked retention figure `Assumed` rather than `Sourced`.

  **Staleness is a report, not a gate.** `InstrumentCatalog::currency_checked_before`
  is a query the caller supplies a cutoff to. No test fails on the calendar —
  that makes the build go red with no commit behind it, and a failure nobody
  caused gets silenced rather than fixed, with the silencing outliving the
  staleness. What *is* gated is structural: an adopted act carries a dated check
  and a non-adopted one carries none. That fails when someone adds a manifest,
  which is a change with an author attached.

  All ten adopted manifests carry a check dated 2026-09-11. Three are
  `Consolidated` — Regulation (EU) 2023/1542 at `02023R1542-20260813`,
  Regulation (EU) 2024/1781 at `02024R1781-20240628`, Regulation (EU) 2023/1670
  at `02023R1670-20250620`. The two anticipated horizontal measures carry none:
  they have no text, so there is nothing to check.

  **Migration.** Add `currency` to any `Instrument` literal. `None` is
  compilable and honest — it says the act's currency has not been checked — but
  it makes `is_current_law()` answer `false`, which is the intended pressure.

- **`ProductGroupPayload` gained a required method.**
  *(Breaking: `product_category(&self) -> Option<&str>` has no default
  implementation and the trait is not sealed, so any implementation outside this
  crate stops compiling. Migration: answer it. `None` is a real answer — it says
  the group has no category a passport can state, not that a value is missing.)*

  The method is **deliberately** required rather than defaulted, so a thirteenth
  product group is a compile error until someone has read its act and written the
  answer down. That reasoning stands; what was missing was saying out loud that it
  breaks downstream implementors. The full rationale is under **Added**, where
  this was originally and incompletely filed.

  🚨 **Found by the release checklist, not by review.** `cargo semver-checks`
  reported `trait_method_added` for it while the CHANGELOG called it an addition
  — which is exactly the mismatch step 3 of `docs/governance/RELEASE.md` exists to
  catch, and the reason that step requires the tool's list to *match* the
  Breaking section rather than merely be consistent with the version bump.

  The sibling method `svhc_substances()` landed the same way and **was** recorded
  as breaking; this one was not, which is what made the gap visible.

- **`is_qualified_pass` set a bar below what makes a seal qualified.**
  *(Breaking: `SealChecks::FullValidation` is renamed `AdesValidation` and a new
  `QualifiedValidation` sits above it. `is_qualified_pass` now requires the
  latter. A new `is_ades_pass` answers the weaker question.)*

  `is_qualified_pass` exists to prevent one mistake — reading `TotalPassed`
  alone as "this is a valid qualified seal" when the check behind it may have
  been a bare signature comparison against a self-signed certificate. The guard
  was well placed and the bar was wrong.

  It required `FullValidation`, defined as *"certificate path to a trust anchor,
  revocation status and timestamp, as well as the signature."* Regulation (EU)
  No 910/2014 **Art. 40** applies **Art. 32** *mutatis mutandis* to seals, and
  Art. 32(1) additionally requires that the certificate was a **qualified**
  certificate complying with Annex III **(a)**, **issued by a QTSP (b)**, and
  that the seal was created by a **qualified creation device (f)**. A path to
  *some* trust anchor answers none of those: a certificate can chain, be
  unrevoked and carry a valid timestamp while coming from a CA that is not a
  QTSP, or while its key never went near a qualified device.

  Commission Implementing Regulation (EU) 2025/1945 lays the same distinction
  out structurally: Art. 32(3)/40 gets its own Annex I and Art. 32a(3)/40a — the
  validation of *advanced* seals based on a qualified certificate — its own
  Annex II. Both annexes reference ETSI TS 119 612 *Trusted Lists*.

  That places the rungs precisely, and not where a first reading puts them. A
  generic AdES validation consults no Trusted List at all; **Art. 32a/40a** does,
  but omits the creation-device leg; **Art. 32/40** adds it. So the trusted-list
  requirement separates the bottom rung from the middle, and the device leg
  separates the middle from the top.

  The middle rung is deliberately **not** modelled. Nothing produces it, and a
  variant no adapter reaches is a distinction every caller must handle and none
  can test. The reasoning and the name it should take are recorded on
  `QualifiedValidation` for whoever adds it.

  **Nothing was broken.** No shipped adapter returns that verdict — the local
  backend reports `SignatureOnly`, the hosted one takes the refusing default,
  the ghost reports `None` — so `is_qualified_pass` could not return `true`
  outside tests. That is what made it worth fixing now rather than later: the
  first real validator integration satisfies an AdES-complete check *by
  construction*, and the method would have begun returning `true` for seals
  nobody had shown to be qualified, with nothing at the call site looking amiss.

  No kit can check that an adapter claiming `QualifiedValidation` truly
  consulted a Trusted List; that is work done elsewhere. What the split buys is
  that the claim must now be made deliberately rather than arriving as a
  by-product.

  **Migration.** Rename `FullValidation` to `AdesValidation` at every site.
  Then decide, per adapter, whether it belongs there or at
  `QualifiedValidation` — if it does not consult a Trusted List and read the
  Annex III(j) creation-device indication, it belongs at `AdesValidation`.
  Callers asking "did this verify?" rather than "may a compliance claim rest on
  it?" should move to `is_ades_pass`.

- **A seal recorded everything about itself except the one property that cannot
  be fixed later.**
  *(Breaking: `SealedEnvelope` gains a required field `conformance_level:
  Option<SealConformanceLevel>`, so every struct literal must name it. On the
  wire it is `conformanceLevel`, optional in both directions — an envelope
  written before this field reads back with `None`, and a `None` is omitted
  rather than serialised as `null`. The seal port conformance kit gains rule 6,
  `seal.misrecorded_level`.)*

  `SealConformanceLevel` already carried the argument for why the level belongs
  on the request: a `BaselineB` seal stops verifying when its signing
  certificate expires, ESPR retention outlives certificate lifetimes
  comfortably, the seal is bought once, and the document it covers is
  retention-locked — so the choice cannot be corrected afterwards.

  Every word of that is about the *stored* seal, and the stored seal did not
  record it. `SealedEnvelope` carried the format, the certificate reference, the
  time and the placeholder flag. `survives_certificate_expiry` existed on the
  enum and could not be answered for any individual passport, because nothing
  persisted said which level that passport's seal was bought at. Recovering it
  meant parsing the `.p7s` by hand.

  The failure compounds over time rather than staying still. A node that runs a
  development backend at `B`, then moves to a hosted provider at `T`, then to
  `LT`, leaves behind three populations of passport that are indistinguishable
  in storage — and the ones that will stop verifying first are the ones nobody
  can now identify.

  The field is deliberately a **record of what was requested, not proof of what
  arrived** — the same standing as `signingCertRef`, which names the certificate
  the seal claims rather than one anybody verified. What the bytes actually
  carry is the validator's answer, and the two agreeing is the cross-check.

  `None` means **not recorded**, never that the level was low. Adapters that
  cannot tell what their provider produced are entitled to say so, and rule 6
  permits it; what rule 6 refuses is an envelope recording a level that
  disagrees with the request it answered.

  Adding that rule also changed what the kit has to probe. It previously asked
  for `supported_levels.first()` and left the rest to the refusal sweep, which
  is the wrong half: a level outside the advertisement is *refused*, so no
  envelope comes back and nothing can be misrecorded. A misrecording only
  happens on a request the adapter accepts. So `check_seal_port` now probes
  every advertised **(format, mode, level)** triple rather than every
  (format, mode) pair, and `ConformanceReport::combinations_checked` counts
  triples accordingly. That is rule 2
  (`seal.substituted_format`) on the axis where a wrong value is permanent: a
  specific, false claim about long-term verifiability, written into a record
  that is retention-locked the moment it lands.

  `sealed_at` is also documented properly for the first time. It is this node's
  clock at the moment the backend answered — not a trusted timestamp, and not
  necessarily when the signature was formed. A seal carries an independently
  established signing time only from `BaselineT` upward, where a timestamp
  authority attests it; at `BaselineB` there is no such token anywhere in the
  envelope. No behaviour change, but the field read as evidence and was not.

  **Migration.** Add `conformance_level` to every `SealedEnvelope` literal.
  Adapters that know what they asked for should echo the request's level;
  adapters that do not should pass `None` rather than guess. Stored envelopes
  need no migration — the field is optional on read.

- **`PROTECTED_PATCH_FIELDS` was a deny-list, so a modelled envelope field was
  patchable unless someone remembered to add it.** Eleven were on the wrong side
  of that default: `granularity`, `productGroup`, `productId`, `commodityCode`,
  `placedOnMarketDate`, `responsibleOperator`, `batchId`, `manufacturer`,
  `qrCodeUrl`, `updatedAt` and `materials`. All eleven are now protected.

  *(Breaking: `patch_fields` rejects deltas touching any of them. `just semver`
  does not flag it — the constant's type is unchanged and only its value grew —
  which is precisely why it is recorded here by hand. Migration: set these at
  create, through `update()`, or through the transition that owns them; a
  published record's identity, registration data or legal timing is corrected by
  superseding it, not by patching it.)*

  Each entry earns its place for a reason the deny-list default never made anyone
  state. `granularity` is checked independently by the registry — IR (EU)
  2026/1778 Art. 8(7)(c) has the Commission confirm a passport's conformity with
  the level it was registered at, and Arts. 8(4)–(5) hang the batch and model
  identifier links off that level, so a level that moves after registration
  desynchronises the record from a check already performed on it.
  `commodityCode` is registration data the registry validates against the ranges
  its product group permits. `productGroup` decides which schema validates the
  passport and which instruments apply. `placedOnMarketDate` is what every
  effectivity and retention calculation keys on. `responsibleOperator` was the
  odd one out beside `operatorIdentifier` and `facility`, its two neighbours in
  the same snapshot. `materials` is inside the signed public view, so the
  `componentRefs` argument applies unchanged: patching it leaves the served body
  no longer verifying against its own signature.

  🚨 **No shipped path was reachable**, and that is the point rather than a
  mitigation. The one consumer that patches through a user-facing route builds
  its delta from an allow-list of its own, so none of the eleven could be
  written through it. But that guard lives in a consumer, and this list is the
  contract every other implementor inherits — including the PostgreSQL backend
  that derives from it.

  **The durable half is a test, not the eleven entries.** `PASSPORT_WIRE_KEYS` is
  now checked against the protected list and a declared patchable one: every
  serialised envelope key must be classified, nothing may be in both, and neither
  list may name a key that is not a wire key. Adding a field to `Passport` fails
  that test until someone deliberately places it. The previous default answered
  the question by saying nothing, and a permission granted by silence is the one
  nobody reviews.

- **The SVHC candidate list had no consumer, and no way to be given a newer one.**
  *(Breaking: `check_svhc_declarations` takes a second argument, a
  `&CandidateList`. `CandidateListProvenance` and `candidate_list_provenance()`
  are removed, folded into the new `CandidateList` in
  `dpp-rules::chemicals::svhc`. `SvhcFindingKind::NotInEmbeddedList` is renamed
  `NotOnCheckedList`. `ProductGroupPayload` gains a required
  `svhc_substances()`. `LINT_PACK_VERSION` is now `1.1.0`.)*

  Two problems, and the second was the larger one.

  `ECHA_CANDIDATE_LIST` was a compiled-in constant, so the only way to deliver a
  newer list was a crate release. ECHA adds to the Candidate List on no fixed
  calendar and each addition starts a six-month SCIP notification deadline, so an
  operator who skips a version keeps checking against a stale list with no signal
  that they are behind.

  But nothing was checking anything. `check_svhc_declarations` had **no caller**
  outside a doc example — not in this workspace, not in the Wasm plugins. What
  ran was `validate_svhc_substances`, which is structural only: CAS format,
  non-empty name, concentration in range. A well-formed declaration of a listed
  substance at 5% was indistinguishable from one of a substance that is not on
  the list at all.

  **The list is now consulted.** Three lints in the new
  `dpp-rules::lint::svhc`, dispatched from `lint_product_group_data` for every
  product group whose schema carries a declaration — electronics, furniture,
  mattress, textile and toy:

  - `svhc.article_33_communication_owed` — on the list, at or above the 0.1% w/w
    threshold, so REACH Art. 33 downstream communication is implied
  - `svhc.not_on_checked_list` — not on the list that ran, which is a question
    and never a clearance
  - `svhc.candidate_list_partial` — attached once when the list that ran was
    incomplete, so a clean result cannot be read as "no SVHCs present"

  **Lints, not validation errors, and the reason is the completeness.** The
  embedded snapshot holds 32 of the 253 substances on the official list at the
  same revision. A check that partial must not refuse a publish in either
  direction: it cannot say "this is not an SVHC", because absence from the
  snapshot is absence of knowledge, and it must not block a declaration it does
  recognise, because declaring is the correct behaviour. `LintResult` is
  non-binding by design, which is the honest strength for this check.

  These run outside the product-group match, so the four groups with no lint pack
  of their own get them without having to grow one. That is what makes REACH
  Art. 33 reaching every article expressible here at all.

  **`CandidateList` binds the list to its own provenance.** They were two things —
  a `const` slice and a separate `CandidateListProvenance` describing it — which
  is safe only while exactly one list exists. Once a newer one can be supplied, a
  provenance value travelling separately can describe a different list than the
  one a finding set came from, and a finding set means nothing except with
  respect to a specific list. Every finding now states the revision that produced
  it.

  **What this is not.** No bundle delivery. Nothing here loads a list from
  anywhere; `check_svhc_declarations` takes one so that a caller *can*, and
  `lint_product_group_data` passes `CandidateList::embedded()`. Threading a
  supplied list to that call site is the follow-up, and it is a smaller step now
  that there is a consumer to thread it to.

  **Migration.** `check_svhc_declarations(&subs)` becomes
  `check_svhc_declarations_embedded(&subs)` for identical behaviour, or
  `check_svhc_declarations(&subs, &list)` to supply one. `candidate_list_provenance()`
  becomes `CandidateList::embedded()`; `.embedded_count` becomes `.entry_count()`,
  `.as_of` and `.official_count` and `.is_complete()` are unchanged. A payload
  implementing `ProductGroupPayload` must add `svhc_substances()` — return `None`
  where the group's schema declares no such field, which is a different answer
  from `Some(&[])` and is why there is no default implementation.

- **The manufacturer's country had no field, so it was written into the address.**
  *(Breaking: `ManufacturerInfo` gains `country: Option<String>`. The struct is
  not `#[non_exhaustive]`, so every struct-literal construction must add the
  field; `country: None` reproduces the previous behaviour exactly. Additive on
  the wire — `#[serde(default)]`, so a stored document written before the field
  existed still deserialises, as `None`.)*

  Country was not modelled, so five bulk importers mapped a `manufacturerCountry`
  column onto `address`, and the battery importer accepts a full
  `manufacturerAddress` under the same alias — leaving nothing downstream able to
  tell which of the two a given passport carries. A two-letter code, an English
  country name, a localised name and an omission were all equally acceptable and
  equally unusable.

  It is structural rather than descriptive. Whether an economic operator is
  established in the Union is what separates a manufacturer from an importer or
  an authorised representative, and that distinction decides who carries the
  passport obligation. The registry identifies operators by EORI, which is
  country-prefixed and cannot be cross-checked against a country buried in free
  text. Every product group's own `countryOfOrigin` is already constrained to
  `^[A-Z]{2}$` across 30 schema declarations; the manufacturer's country was the
  one with no field to constrain.

  `ManufacturerInfo::validate_country` is a **membership** check against the
  assigned ISO 3166-1 alpha-2 set (`dpp_rules::country_code_valid`), not a
  two-uppercase-letters shape check — `XX` and `QZ` are refused, where a regex
  would pass them. `Passport::validate` runs it, and the rule also has a home
  callable before a `Passport` exists, because the importers that populate the
  field validate a row first.

  A plain `String` and not a newtype, matching the roughly twenty other
  country-shaped fields across these crates. There is no country newtype today;
  introducing the first one here would make this field stricter than all of them,
  and converting them all is a separate change.

  **Migration.** Add `country: None` to every `ManufacturerInfo` literal, or
  `Some("DE".into())` where the code is known. Nothing else changes, and stored
  passports are unaffected.

- **The passport can now say who is answerable for the product, and under which
  law.** *(Breaking: `ResponsibleOperator` and `OperatorRole` move from
  `transfer` to a new top-level `operator` module — the crate-root re-exports
  `dpp_domain::ResponsibleOperator` and `dpp_domain::OperatorRole` are unchanged,
  but `dpp_domain::transfer::operator::*` paths are gone. `ResponsibleOperator`
  gains three `Option` fields; `OperatorRole` gains a variant, and it is
  `#[non_exhaustive]`, so a downstream `match` already needed a wildcard.
  `Passport` gains `responsible_operator`, additive on the wire.)*

  **Annex III, point (k)** asks the passport to carry "the name, contact details
  and unique operator identifier of the economic operator established in the
  Union responsible for carrying out" the relevant tasks. None of the three was
  in the passport. `operator_identifier` looks like the third and is not: its own
  documentation says it is the *publisher*, frozen at publish, explicitly not who
  is responsible now. The name and role lived on `ResponsibleOperator` inside the
  transfer chain, which the passport does not carry. Contact details were
  modelled nowhere.

  `Passport::responsible_operator` carries all three by value, the same choice
  `facility` makes and for the same reason: a signed passport stays a complete
  record independent of a registry that can move underneath it. **Art. 9(1)**
  requires passport data to be "accurate, complete and up to date", and a
  published passport is immutable, so keeping it current means issuing a
  corrected successor when responsibility moves — the chain stays the history,
  this is the statement.

  **The basis is recorded, not inferred.** Point (k) is a disjunction — Article 4
  of Regulation (EU) 2019/1020, *or* Regulation (EU) 2023/988, *or* "similar
  tasks pursuant to other Union law applicable to the product" — and
  **Art. 4(5)** limits the first to a closed list of instruments. Of the product
  groups this crate models, only construction (305/2011) and toys (2009/48/EC)
  fall inside it. A model that assumed Art. 4 would be recording a false citation
  for ten of twelve groups, so `ResponsibilityBasis` states which limb applies
  and the catch-all carries its own citation.

  A note for anyone checking that citation: Annex III(k) prints "Article 15 of
  Regulation (EU) 2023/988", and Article 15 of that regulation is *Cooperation of
  economic operators with market surveillance authorities*. The responsible-person
  provision is **Article 16**. Verified identical in the original OJ and the
  consolidation, so it is not a transcription artefact. Nothing turns on it —
  Art. 16(1) applies Art. 4(2) and (3) of 2019/1020 wholesale, so both limbs land
  on the same person performing the same tasks — and the variant is named for the
  regulation rather than an article number so it need not choose between the
  citation as printed and the provision as intended.

  **`OperatorRole` was missing one of the four roles the law names.** Art. 4(2)
  admits a manufacturer established in the Union, an importer where the
  manufacturer is not, an authorised representative, and a **fulfilment service
  provider** where no other is established in the Union — the fallback that stops
  a product having no answerable party at all. That last one had no variant, so
  the case could not be written down. `can_be_art_4_operator` now names the four,
  and it is advisory: three of them carry establishment conditions a role alone
  cannot check.

  **Contact details are a struct because the law never treats them as a string.**
  Four provisions converge on one shape — ESPR Art. 27(6) (manufacturer) and
  Art. 29(3) (importer), Art. 4(4) of 2019/1020, and Art. 16(3) of 2023/988:
  name, registered trade name or registered trade mark, postal address,
  electronic address. `registered_trade_name`, `postal_address` and
  `electronic_address` are those. `electronic_address` is deliberately distinct
  from `did`: a DID document resolves keys, and nothing in it need be a mailbox.

  **Why the module moved.** `passport` is tier 4 and `transfer` is tier 5, and
  imports only point up the ladder, so the aggregate could not reach a type the
  satellite owned. Under the placement rule a thing used by both belongs at their
  nearest common parent, and an economic operator is a value object with no
  aggregate of its own — tier 2, beside `manufacturer` and `facility`. The chain
  records who has *been* responsible and the passport states who *is*; neither
  owns the concept.

  Also corrected: `operator_identifier`'s doc comment quoted Annex III(k) with
  the second and third limbs elided behind a `[...]`, which is how the field came
  to read as though Art. 4 were the only basis.

  **Migration.** `use dpp_domain::{ResponsibleOperator, OperatorRole}` is
  unchanged. Replace any `dpp_domain::transfer::operator::X` with
  `dpp_domain::operator::X`. Add `registered_trade_name: None`,
  `postal_address: None`, `electronic_address: None` to `ResponsibleOperator`
  literals and `responsible_operator: None` to `Passport` literals; all four
  reproduce the previous behaviour, and stored documents are unaffected.

- **A bill of materials could not say how much of what.**
  *(Breaking: `Passport::component_refs` changes element type from
  `Vec<PassportRef>` to `Vec<ComponentRef>`. The wire key `componentRefs` is
  unchanged; its elements are now objects. New `ComponentRef` and `Quantity` in
  `dpp-domain::passport`.)*

  A BOM edge recorded where a constituent's passport is and which hash pins it,
  and nothing else. It could not say how many, how much, or what part the
  constituent plays — which is the question a bill of materials exists to answer.

  `ComponentRef` wraps the reference with an optional `quantity` and an optional
  `role`. `Quantity` is a `value` plus an optional `unit`, where no unit means a
  dimensionless count.

  **Core carries both qualifiers and interprets neither**, deliberately. A
  battery module, a fibre lot and an electronics sub-assembly are not the same
  kind of thing, and no delegated act defines "component" or its granularity for
  any product group in force. `role` and `unit` are free strings for that reason:
  a controlled vocabulary here would be core deciding a product group's
  semantics. Product-group plugins interpret; core transports.

  BOM edges still carry **no** consent requirement, unlike the upward direction.
  Requiring a supplier signature for every assembly is not something a real
  supply chain produces, so a `componentRef` remains a pinned *claim by the
  assembler*, and the verification walk reports it as exactly that.

  **Migration — the old element shape is still read, deliberately.**
  `ComponentRef`'s `Deserialize` is hand-written and accepts a bare
  `PassportRef` as well, mapping it to an edge with no qualifiers. The two shapes
  are disjoint, so this needs no guessing, and serialisation is unaffected: only
  the current shape is ever written.

  This is the opposite of the `derivedFrom` rename's answer, and the difference
  is *where the document lives*. A stored document sits in one node's own
  database: when its shape moves, that node can rewrite it, so failing loudly
  names a problem whose owner can fix it. `componentRefs` is also part of the
  **signed public view**, which other operators' nodes fetch to verify a bill of
  materials — and those passports are signed and belong to someone else, so they
  can never be rewritten. Refusing them would refuse data that is correct,
  current and unforgeable.

  It would also not fail quietly. A verification walk that cannot parse an entry
  reports it as a malformed reference, and a malformed reference is graded as an
  integrity violation — the same class as a hash mismatch. Without the tolerant
  reader, an upgraded node would report a not-yet-upgraded node's bill of
  materials as **tampered**, on evidence that is nothing but a version
  difference. Nodes are independent per-operator deployments, so that skew is the
  steady state, not a migration window.

- **Lineage held one predecessor where Art. 77(7) says several.**
  *(Breaking: `Passport::parent_passport_ref: Option<PassportRef>` is replaced by
  `Passport::derived_from: Vec<DerivationRef>`, and the wire key
  `parentPassportRef` by `derivedFrom`. `PROTECTED_PATCH_FIELDS` and
  `PASSPORT_WIRE_KEYS` carry the new name. A struct literal must replace
  `parent_passport_ref: None` with `derived_from: Vec::new()`.)*

  Regulation (EU) 2023/1542 Art. 77(7) requires a second-life battery to have "a
  new battery passport linked to the battery passport **or passports** of the
  original battery **or batteries**" — plural on both sides. A stationary storage
  pack assembled from several retired EV packs is the canonical second-life
  product, and an `Option` could not represent it at all. This was a data-model
  defect against the plain text, not a missing convenience.

  The edge is also typed now. `DerivationRef` pairs the pinned reference with a
  required `SecondLifeOperation`, so it records *which* of the four operations
  Art. 77(7) names produced the unit rather than leaving it to a field name. The
  four are defined terms, and the boundary between the two repurposing ones is
  the waste status of the input: Art. 3(30) operates on "a waste battery, or
  parts thereof", Art. 3(31) on "a battery, that is not a waste battery".
  `SecondLifeOperation::wire_str` is byte-identical to `TransferReason`'s for the
  four names they share, with a test pinning that, because the rule binding a
  derivation to the transfer of responsibility that consents to it matches one against
  the other and would fail open if they drifted.

  **Migration.** There is no read path for the old key, and a document carrying
  it is now **refused rather than silently emptied**.

  `Passport` sets no `deny_unknown_fields` — deliberately, so a document written
  by a newer build stays readable by an older one — which meant serde ignored
  `parentPassportRef` and handed back a passport whose `derived_from` was empty.
  The record loaded, reported no error, and had quietly lost a value its
  signature still covers: a second-life passport forgetting the predecessors
  Art. 77(7) requires it to link to. New `REMOVED_ENVELOPE_KEYS` records the old
  key and its replacement, and `Passport::from_stored` checks it before anything
  else, returning the new `DppError::RemovedEnvelopeKey`. A plain
  `serde_json::from_value::<Passport>` that bypasses `from_stored` still drops
  the key silently; `from_stored` is the supported way to read a stored document.

  Anything holding passports written before this release must rewrite the key
  before upgrading — and a rewritten document no longer verifies against its own
  signature, which covers the old name. Refusing to read is the right failure but
  is still a failure: there is no version of this that a real passport survives
  without a migration written for it. This was taken knowingly while the project
  has no published passports to strand; `Passport::schema_version`'s doc comment
  records why that licence is temporary and what the next envelope rename owes.

### Added

- **Nothing could say whether a battery owed a passport at all.**
  `dpp_rules::batteries::passport_scope` answers Reg. (EU) 2023/1542
  **Art. 77(1)**, read verbatim from the consolidated text
  `02023R1542 -- EN -- 31.07.2025 -- 002.004`, **p. 82**:

  > "From 18 February 2027 each LMT battery, each industrial battery with a
  > capacity greater than 2 kWh and each electric vehicle battery placed on the
  > market or put into service shall have an electronic record ('battery
  > passport')."

  The Regulation defines five battery categories; that article reaches **three**.
  Nothing in this workspace could express the distinction, and the consequences
  ran in both directions.

  A **portable or SLI** battery could carry a "battery passport".
  `annex_xiii_requirement` answers `Unknown` for both — correctly, since the
  Commission's data-point guidance does not cover them — but a content gate
  reading `Unknown` demands nothing, so such a record published with almost no
  data while appearing to discharge an obligation that does not exist. And an
  **industrial battery at or below 2 kWh**, which Art. 77(1) exempts outright,
  was held to the full industrial data set. The 2 kWh figure existed only in
  `dpp-calc`, scoping **Art. 8** recycled content — a different article for a
  different purpose.

  `passport_scope(battery_type, capacity_kwh, placed_on_market)` returns five
  outcomes rather than a `bool`, on the same reasoning as
  `Art8Phase`: `NotCovered` · `BelowThreshold` · `CapacityUnknown` ·
  `NotYetBinding` · `Required`. "This category never owes one", "this unit is
  under the threshold", "we cannot tell" and "not yet" are four different
  sentences to put in front of an operator.

  🚨 **`CapacityUnknown` is the load-bearing one.** An industrial battery with no
  stated capacity is *undetermined*, never exempt — answering `NotCovered` would
  excuse a battery on the strength of a missing field. A `NaN` capacity lands
  there too rather than slipping into "below the threshold", which is where it
  would otherwise go, since `NaN` compares false against every bound.

  🚨 **Art. 77(1) says "each industrial battery", not "each *rechargeable*
  industrial battery".** Arts. 7(2) and 10(5) both add "rechargeable" where they
  mean it; this one does not, so narrowing the scope would exempt batteries the
  article covers. The threshold constant is restated here rather than shared with
  Art. 8's: three articles that agree today can be amended separately, and one
  constant would hide the day one of them moves.

  Not wired into the publish gate here — this crate is pure and the gate is the
  platform's. It exists so that side can enforce the scope without restating the
  law, which is what the crate boundary is for.

- **`dpp_domain::trusted_list` — qualified status is a question about a moment,
  not about now.**

  Regulation (EU) No 910/2014 **Art. 22** requires Member States to publish
  trusted lists "in a form suitable for automated processing". That is what makes
  qualified status a fact software can establish rather than a claim it has to
  take from a vendor — and nothing here could read one. `SealChecks::QualifiedValidation`
  is consequently unreachable: no adapter can honestly produce it.

  This adds the half that is fixed by regulation rather than by deployment:
  `TrustServiceType` and `TrustServiceStatus` from ETSI TS 119 612 V2.3.1 — the
  standard Commission Implementing Regulations (EU) 2025/1945 and 2025/1946 both
  name normatively — and `TrustServiceHistory`, which answers what a service's
  status was at a given time.

  **The point-in-time rule is the reason this is a type and not a boolean.**
  Art. 40 applies Art. 32 to seals, and Art. 32(1)(b) asks whether the
  certificate *"was issued by a qualified trust service provider and was valid at
  the time of signing"*. A passport sealed in 2027 by a provider whose status was
  withdrawn in 2029 is still validly sealed; a present-tense check reports it as
  unqualified and is wrong. The reverse is worse — a provider granted in 2029
  would certify a 2027 seal that never was qualified. Trusted lists retain
  history indefinitely (TS 119 612 clause 5.3.12, retention `65535`) precisely so
  the past question can be asked, and both directions are pinned by tests.

  `status_at` returns `Option` rather than defaulting to withdrawn: *"the list
  does not reach back that far"* and *"the service was not qualified"* are
  different findings, and only the first leaves room for another source.

  Two modelling notes. `TrustServiceStatus` names only `Granted` and `Withdrawn`
  because clause 5.5.4 permits only those two for any service type that confers
  qualified status; the other eleven URIs belong to national or pre-eIDAS axes
  and are kept readable, not comparable — `undersupervision` is not a lesser
  `granted`. And `TrustServiceType` is a URI newtype rather than an enum, because
  ETSI adds service types as the Regulation grows trust services, and eIDAS 2 did
  exactly that.

  `TrustServiceType::REMOTE_QSEAL_CD_MANAGEMENT` is the **Art. 39a** entry — the
  service a cloud-sealing arrangement needs, whose Art. 51(3) transitional
  expired on 21 May 2026. It differs from its non-qualified twin by four
  characters and completely in legal effect, which a test pins.

  **Nothing fetches or parses a list yet**, and no verdict in this crate rests on
  one. That is stated in the module documentation rather than left to be
  discovered.

- **The bound a continuity snapshot states was signed, and then read by
  nobody.** New `dpp_vc::snapshot` — `verify_snapshot_bound` and
  `SnapshotBound`. An expired snapshot verified as valid, because the deadline
  was written into the document, signed with it, and never checked.

  Four outcomes, and deliberately **no `is_valid()`**: `Absent` (no outer proof
  — every live read, and every passport signed before bounds existed),
  `Current`, `Expired`, and `Unproven` with a reason. Two different questions
  get asked of a snapshot — *is a bound claimed here, and does it hold?* and
  *may this copy be served?* — and only the caller knows which it means, since
  the second depends on where the copy came from and this crate cannot see
  that. An `is_valid()` would have to guess, and whichever it guessed would be
  silently wrong for the other. `VerificationResult` one module away carries
  `Expired` alongside `is_valid()`; this deliberately does not follow it. The
  two accessors that exist are `is_expired()` and `proven()`; everything else
  is a `match`.

  **The content is re-canonicalised, not merely signature-checked.** A valid
  signature over other bytes is still a valid signature, so a verifier that only
  checked the signature would accept a rewritten `validUntil` — which is the
  attack the outer proof exists to stop. The JCS bytes are recomputed from the
  parsed document and compared against the proof's payload segment, and a probe
  confirms that removing the recompute makes the forged-deadline case pass.

  **`Absent` is the sharp edge.** Strip the proof from an expired snapshot and
  keep the dates, and the answer is `Absent`, not `Expired`: an unverified
  `validUntil` is attacker-editable text, so the pair is treated as absent
  rather than trusted. That is correct for a live read and means *the bound was
  stripped* for a copy off a static tier — and only the caller knows which it
  fetched. Written on the type, with a test named for it.

  `CLOCK_SKEW_TOLERANCE` is 5 minutes and public, so it is a number someone can
  disagree with. Zero would make a verifier a few seconds fast reject a snapshot
  renewed moments ago, and the failure would look like expiry rather than skew.

  `Unproven` folds tampering, a wrong key, a non-string proof and unreadable
  timestamps into one variant: they are one thing to a caller — *something
  asserted a bound and the assertion does not hold* — and none of them is
  expiry, which is the distinction that had to survive.

  This checks the **outer** proof only. The publish-time `publicJwsSignature` is
  a separate question with a separate answer, and a caller serving a passport
  needs both — said in the function's own docs so the split is not inferred.
  Additive: a document with no outer proof verifies exactly as it did before
  this module existed, which is asserted rather than assumed.

- **A credential could narrow itself to a product category, and nothing could
  read one off a passport.** New `ProductGroupPayload::product_category` and
  `ProductGroupData::product_category`, answered by all twelve product groups.

  ⚠️ **Also breaking, and listed under **Breaking** as well** — see
  *"`ProductGroupPayload` gained a required method"*. `cargo semver-checks`
  reports `trait_method_added` for it: the trait is not sealed and the method has
  no default, so an implementation outside this crate stops compiling. That is
  deliberate, for the reason given below, but it is a break and belongs in both
  places.

  `verify_credential_claims_with_trust` has taken a `required_product_category`
  all along and there was nothing to pass it. This is the missing half.

  **Which field is the category is a fact about the act, not about the data.**
  Seven groups carry one and name it five different things — `batteryType`,
  `productFamily`, `productType`, `productCategory`, `tyreClass` — because each
  act names its own axis and none of them agreed. So each group answers for
  itself, the same arrangement `model_identifier` already uses. The method is
  required rather than defaulted, so a thirteenth product group is a compile
  error until someone has read its act and written the answer down.

  **`None` is not "unscoped".** Five groups model no category, and `Other` is an
  untyped payload this build cannot interpret. A caller enforcing scope must
  read an unanswerable axis as *unsatisfied* — a restriction that cannot be
  evaluated has not been met — never as satisfied, which reads the restriction
  as its opposite. Said on the accessor, where the `None` comes from, rather
  than left for the caller to infer.

  The authority on legal values is the group's own schema enum, **not** the
  catalog's `productCategories`, which is a curated subset: a furniture passport
  may lawfully be a `bed`, which the schema allows and the catalog does not
  list. Each `None` records why in the group's own file, including the two
  catalog entries that were wrong — aluminium's categories were its
  `productionRoute` enum, and textile's were defined by no schema at all.

  Answering a category is also checked to *read the record*: each `Some` must
  appear in the serialised payload, so an accessor returning a constant that
  happens to match the fixture fails. That is what separates reading the
  category field from returning something that looks like one.

  Also fixed: the conformance gate
  `every_product_group_with_an_embedded_schema_round_trips_through_its_current_schema`
  carried `assert_eq!(samples.len(), 11)` with a comment saying it existed so
  that a product group added to the enum without a sample could not silently
  skip the gate. **Mattress was that group** — it has a variant and an embedded
  schema, and the count had been carried to 11 rather than the sample added, so
  the one group the gate skipped was one it was named to cover. Fixture added,
  count at 12.

- **A schema version bump now leaves a record of what it changed.**
  `docs/architecture/SCHEMA-CHANGES.md` is generated from the schema files —
  one section per product group, one table per version bump, naming every
  property added, removed, retyped or re-constrained, plus what became required.
  Regenerate with `just schema-changes`; the test that produces it fails if the
  committed copy has drifted, so the record cannot fall behind.

  Until now the only account of a bump was the CHANGELOG entry beside it, which
  is written by hand — a restatement of a fact that lives in the JSON, and
  restatements drift. Three readers wanted the answer and none had it: a reviewer
  worked out whether a bump was additive by reading raw JSON, the prose record
  was also the only thing that could be wrong, and a downstream consumer
  repinning had no way to see which product groups a bump touched.

  Committed rather than attached to a CI run, for the reason the engine commits
  its bundled OpenAPI: an artifact reviewable in the diff that causes it gets
  read.

  New public surface in `dpp-domain::schemas`: `diff_schemas`, `SchemaDiff`,
  `PropertyChange`, `ChangeKind`. The walk recurses through nested objects and
  array `items`, so a field added inside a sub-object is reported at its full
  path rather than as a change to its container.

  **Two things it deliberately does not do.** It is not a compatibility verdict —
  `is_purely_additive()` is a statement about *shape*, while whether stored
  documents still read is answered by the frozen fixtures in `schema_compat.rs`,
  which test it rather than infer it. Two answers to one question is how they
  come to disagree. And it does not walk `oneOf`/`anyOf`/`allOf` branches:
  battery's `stateOfHealth` is the live example, and a field added inside one
  branch shows as no change. Pairing branches across two versions can be got
  wrong, and a confidently wrong diff is worse than a gap that is written down.

- **Product-life status had nowhere to live.** New `LifeStatus` on
  `dpp-domain::passport`, carried by `Passport::life_status`.

  `PassportStatus` is a **publication** lifecycle — draft, published, suspended,
  archived, superseded, deactivated. Annex XIII point 4(c) of Reg. (EU) 2023/1542
  wants a **product-life** status. They are orthogonal, most obviously for a
  repurposed unit whose passport is perfectly ordinarily `Published`, so the
  change-of-status information the Regulation requires had no home.

  **Five values, and they are the Official Journal's own strings.** Point 4(c)
  (OJ L 191, 28.7.2023, p. 109) defines the status as `'original'`,
  `'repurposed'`, `'re-used'`, `'remanufactured'` or `'waste'`. Every other wire
  vocabulary in this crate is camelCase and this one is not, deliberately: the
  annex does not name concepts for us to spell as we like, it enumerates literal
  values. `re-used` keeps its hyphen for that reason — `reused` would be a value
  the instrument does not contain. A test pins all five against the quoted text.
  There is no sixth: "approaching end of life" appears nowhere in the Regulation,
  and an earlier draft of the design note carried it in place of `'original'`.

  **Not public.** Point 4's heading is "INFORMATION AND DATA RELATING TO AN
  INDIVIDUAL BATTERY ACCESSIBLE ONLY TO PERSONS WITH A LEGITIMATE INTEREST", so
  the field is `Disclosure::Individual` in `PASSPORT_FIELD_DISCLOSURE`. That
  entry is load-bearing rather than decorative, and a test asserts it: the
  passport policy's `default_disclosure` is `Public`, so an envelope field nobody
  classifies is served to anonymous readers. Its absence, not its presence, is
  the silent failure.

  **The waste transition is a new passport version.** Four of the five values are
  set at create, because each Art. 77(7) operation produces a new passport and a
  second-life unit is born knowing its status. `'waste'` is the one transition
  that happens to a record that *continues* — Art. 77(7)'s second subparagraph
  moves responsibility on a battery becoming waste and mandates no new passport,
  while point 4(a) expects values reported "when it is subject to changes in its
  status". A create-time-only field could never reach one of the five values the
  law enumerates. So `lifeStatus` joins `PROTECTED_PATCH_FIELDS`, which forces
  the transition through `supersedes_id` + `version`: §4's existing answer to "a
  signed field must change", with an audit trail. A dedicated port method would
  have re-signed the served body, which is a version bump wearing a disguise.

  `Option`, and `None` is the ordinary case for most product groups: only
  Reg. (EU) 2023/1542 defines this vocabulary, and a textile passport asserting
  `'original'` would be borrowing a battery term for a question its own
  instrument does not ask.

- **A waste handover could not be recorded as one.** New
  `TransferReason::WasteHandover`.

  Art. 77(7)'s second subparagraph names three recipients — the producer, the
  producer responsibility organisation where appointed under Art. 57(1), or the
  waste management operator selected under Art. 57(8) — and `TransferReason` had
  no variant for any of them.

  Deliberately **not** folded into the four `SecondLifeOperation` values: that is
  a different vocabulary. Those describe second-life *processing* that yields a
  new unit; this records a handover on a record that continues. Folding them
  would let the lineage-consent rule match a waste handover against a derivation
  edge, which is not the consent that rule looks for.

- **A passport could claim a life status its own lineage contradicted.** New
  `dpp_rules::lineage::check_life_status_consistency`, reporting a `StatusDefect`.

  A passport claiming `'remanufactured'` whose only derivation edge says
  `repurposing` is inconsistent on its face, and nothing checked. Store it, then
  check it — the same shape as the derivation-consent rule next door.

  **Storing beats deriving, and the plural case is why.** Deriving the status
  from `derived_from` is tempting and does not survive Art. 77(7) permitting
  several predecessors with nothing forcing them to share an operation: a unit
  built from one repurposed and one remanufactured predecessor has no unambiguous
  derived status. So the rule asks that **at least one** edge support the claim,
  not that every edge agree — requiring agreement would make that lawful record
  unrepresentable. `repurposed` is supported by either repurposing operation,
  since Art. 3(30) and Art. 3(31) differ by the waste status of the *input*
  rather than the outcome.

  **`'waste'` is exempt, and that is not an oversight.** A waste battery's
  derivation edges still describe how it was manufactured and say nothing about
  whether it is now waste. A repurposed unit that later became waste carries a
  `repurposing` edge and a `waste` status, and both are correct — checking one
  against the other would report an entirely ordinary record as inconsistent.

  `UnknownStatus` is unreachable from core, whose `LifeStatus` is a closed enum.
  It exists for the Wasm plugins, which hand this crate JSON string fields, and
  it is reported rather than ignored because the fail-open reading of an invented
  value is to treat it as consistent with anything.

- **A ruleset that missed `all_rulesets()` escaped both provenance tripwires.**
  New `every_ruleset_impl_reaches_the_registry` scans `dpp-calc` for
  `impl Ruleset` and fails on any type absent from the registry.

  `all_rulesets()` is hand-maintained, and two safety properties are asserted by
  *iterating* it: `an_unsourced_ruleset_may_not_claim_its_numbers_are_law`, which
  keeps the fail-closed `ParameterBasis::Sourced` default honest, and
  `every_ruleset_declares_the_numbers_it_computes_with`, which stops a ruleset
  hashing the empty parameter set into its `ruleset_content_sha256`. Both simply
  stop applying to a ruleset nobody registers. The one gate that existed ran the
  other way — `active_map_entries_reference_real_rulesets` checks that a
  calculator-map entry names a ruleset that exists, never that a ruleset reaches
  the list. So adding a threshold file and forgetting the row withdrew both
  guarantees silently, and nothing in review looked wrong, because the diff that
  should have carried the row is the diff that didn't.

  It is a source-text gate because Rust cannot enumerate a trait's implementors
  on stable. The alternatives are a registry macro — a new dependency plus
  link-section tricks that do not suit the `wasm32` targets this workspace builds
  for — or a proc-macro attribute on every impl, which is the same "remember to
  add it" problem wearing a different hat.

  **Two exemptions, both structural rather than a name on a list.** A type
  parameterised *only by lifetimes* cannot be a row at all, since
  `&'static [&'static dyn Ruleset]` requires a `'static` value; wrappers like
  `FilledRepairabilityRuleset` also delegate identity, effectivity and basis to a
  base ruleset that the gate does require to be registered, so both properties
  are still asserted against the base. Modules a parent declares
  `#[cfg(test)] mod …;` hold test doubles rather than shipped rulesets. Neither
  exemption is generous: `Foo<Bar>` is *not* exempt, because it can perfectly
  well be a `'static` row, and neither is an inline `#[cfg(test)]` block inside a
  shipping file.

  The gate reports both directions. A registered name with no impl found means
  the scanner has drifted rather than that the row is wrong — which is the
  vacuous pass a source-text gate has to defend against, since a parser that
  quietly stops matching would let this test succeed while checking nothing.

- **A second-life claim could move regulatory responsibility by asserting it.**
  New `dpp_rules::lineage::consent` binds a derivation edge to the transfer of
  responsibility that consents to it.

  A hash-pin proves the target has not been *modified*. It says nothing about
  whether the target's operator agreed to the relationship, and Reg. (EU)
  2023/1542 Art. 77(7) moves regulatory responsibility to the operator placing
  the second-life unit on the market. Anyone could publish a passport claiming to
  derive from anyone else's product, and nothing checked.

  `check_derivation_consent` reports one finding per unsupported edge:
  `NoTransfer`, `OutgoingAuthorisationMissing`, `NotAccepted`,
  `IncomingOperatorMismatch`, `OperationMismatch` — ordered so the most
  fundamental defect is the one reported, rather than burying a missing
  authorisation under a reason mismatch. Bill-of-materials edges deliberately get
  no such requirement: demanding a supplier signature for every assembly is not
  something a real supply chain produces.

  **What the rule rests on, stated precisely because the design note had it
  wrong.** That note justified this by saying a transfer record is "dual-signed
  by both operators". It is not — `TransferRecord::node_acceptance_attestation`
  says so at the field: the acceptance half is the hosting node's attestation
  that the step ran, not a signature by the incoming operator, who has no key on
  the node recording it. The conclusion survives for a different reason: the
  consent this rule needs is the **predecessor's**, and in a second-life transfer
  the predecessor's operator is the *outgoing* party — so the half that is a
  genuine party signature is exactly the half that matters. Acceptance is still
  checked, as a status rather than as a second signature. Doc comments that
  repeated the wrong claim are corrected.

  The rule cannot tell whether a transfer concerns the predecessor a given edge
  points at: an edge identifies its target by URI, a transfer by passport id, and
  resolving one to the other is a network fetch. **The caller correlates and the
  rule checks** — so an edge whose caller found no transfer is reported as
  unconsented, which is the correct reading of "no evidence was found". Enforcing
  it therefore happens platform-side; this crate carries the rule.

- **`InstrumentCatalog` had no fold for the one question a gate actually asks:
  does this product group carry a live passport obligation right now?**
  New `passport_obligation_live`, the conjunction of `determinable_for` and
  `passport_required_for`.

  Every other compound question already folds here — `retention_for` takes the
  maximum and degrades the basis if any contributing figure is assumed,
  `passport_due_for` takes the earliest date, `granularity_for` takes the most
  granular level — so that a consumer never restates a rule about how obligations
  compound. This one was left to each caller to write out.

  Neither operand answers it, and both ways they come apart are already modelled
  here. An act can bind today and require **no passport at all** — `RegulatoryStatus`
  cites ESPR Arts. 24–25 for that case — so `determinable_for` alone says "yes"
  for a group that owes nothing. An act can require the information while the
  passport duty is discharged through another system —
  `PassportObligation::DisplacedBy`, with ESPR Art. 9(4)(b) and EPREL as the
  worked example — so `passport_required_for` alone says "yes" where nothing is
  bindingly determinable. A caller reaching for either on its own enforces an
  obligation that does not exist, or misses one that does.

  **Both operands stay public**, deliberately. "A passport is required" and "a
  determination can be made" are different questions, and a caller *reporting*
  the catalog needs them apart — an obligation can exist while the implementing
  acts that would make it determinable do not, and saying so is more honest than
  one boolean. Anything that gates wants the fold; anything that renders wants
  the halves.

- **The signed ruleset-bundle channel had nothing on the other end.** It
  verified payloads that no crate read, so `CalculationReceipt::bundle_version`
  was structurally always `None` and the fail-closed verification path had never
  been reached from a caller whose behaviour depended on it. `dpp-calc` now
  enables `dpp-rules/bundle` and is that caller.

  **Bundles deliver parameters, not rulesets.** `RulesetId` and `RulesetVersion`
  stay `&'static str` literals, so nothing arriving over the channel can
  introduce a ruleset that was not compiled in — a new delegated act still needs
  a release. That is the deliberate limit of this design.

  New `RulesetParameters` — the numbers a ruleset computes with, as named groups
  of canonical JSON — plus a required `Ruleset::parameters()`. Groups rather than
  loose scalars because a set like the repairability weights has an invariant
  across its members (they must sum to 1.0), and replacing one weight without the
  others would break it silently.

  `parameters::fill` is the single enforcement point: a `Sourced` ruleset is
  refused outright, an `Assumed` one accepts a group at a time, and a group the
  ruleset does not declare — or one whose JSON type changed — is **named rather
  than dropped**. Serde's default would discard an unrecognised key, so a bundle
  misspelling `weights` would change nothing, report success, and leave every
  receipt agreeing with the unchanged numbers.

  **Two new receipt fields, and they had to land now.**
  `canonical_bytes_for_signing` serialises the whole receipt minus `jws`, so a
  field added after the first receipt is issued changes the signed bytes for
  every receipt after it.

  - `ruleset_content_sha256` — always present: the JCS hash of the parameters
    actually used. `ruleset_id` and `ruleset_version` say *which rule*; this says
    *which numbers*. Two receipts citing the same id and version, computed by
    builds carrying different thresholds, were previously indistinguishable — and
    since `bundle_version` was always `None`, that was every receipt.
  - `bundle_content_sha256` — the manifest's committed hash, beside
    `bundle_version`. Either alone is weak: a version is a label the publisher
    chose and may reuse, and a hash with no version does not say which release to
    fetch.

  **Breaking, and both for the same reason.** `with_bundle_version` is removed:
  it could stamp a bundle version onto a receipt whose parameters had never been
  filled, which is the inconsistency these fields exist to rule out. All three
  are now read off the ruleset inside `for_ruleset`, so a receipt cannot name a
  bundle while its parameter hash still describes the baseline. And
  `CalculationReceipt::new` is now crate-private: it takes an id and a version
  *string*, not the ruleset they came from, so it cannot populate the parameter
  hash and would leave an empty one that looks present. Every call site already
  used `for_ruleset`, which the doc already pointed to.

  `Ruleset` gains a required `parameters()`, so any implementor outside this
  crate must add one. Deliberate: see above for why it cannot default.

  `FilledRepairabilityRuleset` wires it end to end. It implements
  `RepairabilityRuleset`, so `repairability::calculate` accepts one without
  knowing a bundle exists. It also enforces what the kernel has no business
  knowing: weights must be non-negative and sum to 1.0, and bands must be
  strictly descending. Nothing else checked — the score is `2 × Σweights × 5` at
  most, so a bundle whose weights summed to 1.6 put a "0–10" score as high as 16
  on the scale the A–E bands are written against, with a receipt attesting to all
  of it. Verified by removing the check and watching the test fail.

  Non-negativity is a separate condition, not a restatement of the sum: a weight
  is a *share* of the scale, so a negative one both inverts its parameter — a
  better sub-score lowering the total — and defeats the sum check itself.
  `disassembly: 2.0` with `spareParts: -1.0` and four zeros sums to exactly 1.0,
  and scored a product **20.0, banded A** on the disassembly parameter alone.
  Confirmed by running it against the code before the check existed.

  Two refusals worth naming. Parameters may be taken only from a `Verified`
  acceptance: `unverified_baseline` exists because a node with no configured
  channel has to start somewhere, and it would otherwise be a way to hand the
  fill path bytes nothing authenticated. And a fill never raises `Assumed` to
  `Sourced` — the channel says who sent the numbers, not what they are, and the
  heuristic's output stays as non-regulatory as its own basis says it is.

  `RepairabilityWeights` and `RepairabilityThresholds` gain
  `deny_unknown_fields`, since they now deserialise from a bundle. Two shapes,
  and only one of them was otherwise silent: a *misspelled* member leaves a
  required field missing so serde refuses it either way (naming what is absent
  rather than what was typed), while an *extra* member alongside all six real
  ones is dropped without a word.

  A `rulesets` key that is not an object is refused for the same reason.
  `serde_json::Value::get` answers `None` to a string, an array and an absent key
  alike, so a publisher shipping `"rulesets": []` would have the bundle appear to
  apply cleanly while every slice in it was skipped.

- **Nothing distinguished a threshold taken from the Official Journal from one
  this project invented.** New `ParameterBasis::{Sourced, Assumed}` in
  `dpp-calc`, exposed as a defaulted `Ruleset::parameter_basis()`.

  Every ruleset in the crate has numbers. Only some of them are law.
  `Art8Phase1Ruleset` carries the recycled-content shares verified against
  Regulation (EU) 2023/1542 Art. 8(2). `LaptopRuleset` carries invented weights
  in a stub whose effectivity is `Pending` and whose basis records the delegated
  act as not yet adopted. Both are "a value the crate already has", and until now
  nothing could tell them apart programmatically.

  Four rulesets carry an explicit `parameter_basis()`, all of them **Assumed**:
  `DisplaysRuleset`, `LaptopRuleset`, `WashingMachineRuleset`, and
  `SimplifiedRepairabilityHeuristic`, whose own basis reads "Non-regulatory:
  simplified repairability heuristic (NOT EU 2023/1669 Annex IV)".

  The other four — `Art8Phase1Ruleset`, `Art8Phase2Ruleset`, `Eu2023_1669Ruleset`
  and `CradleToGateRuleset` — say nothing and are therefore **Sourced** by the
  default. That is on purpose, not an omission: writing an explicit `Sourced` on
  the law-carrying rulesets would make it the thing a new ruleset gets
  copy-pasted with, so the next placeholder would arrive carrying a
  deliberate-looking legal claim instead of the silence the tripwire below is
  built to catch. What holds those four to their claim is the citation
  requirement, not a line of code at each site.

  That last one is why the distinction is not simply "is it a stub". It resolves,
  it governs dates, and its numbers are still ours.

  **The default is `Sourced`, which is the fail-closed direction.** The two
  mistakes are not symmetric: treating law as ours risks silently replacing a
  legal threshold, which is invisible; treating ours as law only leaves a
  placeholder unchanged until someone classifies it. Defaulting also keeps the
  trait addition non-breaking for any implementor outside this crate.

  A tripwire keeps that default honest: a ruleset citing no `source_url` may not
  claim `Sourced`, so a new placeholder cannot acquire legal provenance by
  staying silent. Verified to fail before shipping — claiming `Sourced` on the
  smartphone heuristic makes it fail, naming the ruleset and both remedies.

  Groundwork for the signed-ruleset-bundle channel, where the operative rule is
  that a bundle may **fill** a parameter and may never **override** one that
  comes from law. That rule needs this distinction to be expressible; presence
  alone would either freeze every placeholder permanently or let a bundle
  contradict the Official Journal.

### Documentation

- **The README carried eleven claims that had gone stale, and one that must not
  be made at all.** A release-checklist accuracy pass over the root README —
  every claim re-checked against the tree or a primary source rather than
  re-read.

  **Wrong about the standards.** The six CEN/CLC DPP system standards were said
  to be *"published May 2026"* with an *"OJEU harmonisation citation pending"*.
  The citation exists: **Commission Implementing Decision (EU) 2026/1736**, OJ L
  of **15 July 2026**, citing EN 18216, 18219, 18220, 18221, 18222 and 18223.
  May 2026 is when CEN approved them, which is a different event. The
  no-conformance position is unchanged and its reasoning is now correct — the
  ESPR **Art. 41(2)** presumption attaches to the cited standards, and claiming
  it needs a published assessment, not merely a citation.

  A claim about EN 18239 and EN 18246 being *"at FprEN stage, expected around
  September 2026"* is removed. 2026/1736 does not mention either standard, so
  neither its stage nor its date had a source.

  **Wrong about GS1.** *"GS1 Digital Link v1.2"* appeared in two places, while
  `dpp-digital-link`'s own module docs say that claim has no recorded basis, that
  the parser has not been diffed against 1.6.0:2022, and that naming either
  revision would assert something unverified. The README now claims no revision
  and points at that note — the crate and the README had been contradicting each
  other.

  **Wrong about the schemas.** The version table understated six of the twelve
  product groups (battery stopped at v2.4.0 against a shipped v2.6.0;
  electronics, furniture, aluminium, construction, detergent, steel and toy were
  all listed a minor behind), said `unsold-goods` was v1.0.0 when it ships only
  **v2.0.0**, and omitted **mattress** entirely.

  **Wrong about the traits.** "The 7 port traits" over a table of seven rows
  covering **eight** traits — `ComplianceRegistry` and `ComplianceStrategy` share
  a row.

  **A find-replace residue.** *"product group by product_group"*, left by the
  sector→product-group rename.

  Verified and left alone: the crate list, the plugin count (10), the product
  group count (12), every documentation link, and all five runnable examples.

- **Two operator-identifier citations were read off incomplete text.** Both are
  doc comments; neither changes behaviour. They are corrected because this
  crate's argument is that its citations are checkable against primary sources,
  and these two were checkable and wrong.

  `operator/basis.rs` enumerated the closed list in **Art. 4(5) of Regulation
  (EU) 2019/1020** and omitted **Regulation (EU) 2023/1542** (batteries) and
  **Regulation (EU) 2024/1252** (the Critical Raw Materials Act), each of which
  amended 2019/1020 to insert itself — batteries on **28 July 2023**. The list
  was read off the *original* act rather than the consolidation, and the
  conclusion drawn from it, that "construction and toys fall inside it; the rest
  do not", was therefore false for the product group with the most code in this
  workspace. The Art. 4 limb reaches construction, toys **and battery**.

  `dpp-registry::identifiers` named the ESPR Annex III unique operator
  identifiers as "points (g) and (h)". Annex III's second paragraph names
  **(g), (h) and (k)** and subjects all three to the same ISO/IEC 15459
  conformity. Point (k) is the EU-established operator answerable for the
  Art. 4 of 2019/1020 or Art. 16 of 2023/988 tasks — the class this workspace
  models as `ResponsibleOperator`. The module now also records the consequence
  it does not yet carry: (g) and (h) travel as `OperatorIdentifier` while (k)'s
  identifier is a bare `String`, so only two of the three are shaped to express
  a rule that binds all three.

  `operator/responsible.rs` quotes Annex III(k) verbatim, including the
  Regulation's own cross-reference to "Article 15" of 2023/988 — which is
  *Cooperation of economic operators with market surveillance authorities*, not
  the responsible-person provision at Art. 16. The quote is left exactly as
  enacted and now points at `ResponsibilityBasis::GeneralProductSafety`, which
  already explained the discrepancy and why it changes nothing in substance.

- **`dpp-digital-link` named no version of the standard it implements, and the
  one document that did had no source for it.** EN 18219:2026 — cited by
  Commission Implementing Decision (EU) 2026/1736, and a presumption route under
  Art. 41(2) of Regulation (EU) 2024/1781 — requires a unique product identifier
  to comply with one of its Clause 5 ID schemes. The scheme this crate's
  `/01/{gtin}/21/{serial}` form sits in requires conformance with the **GS1
  Digital Link URI Syntax at a specifically named version**, and clause 6.3.2
  names **1.6.0:2022**.

  A versioned normative requirement cannot be met by an unversioned
  implementation claim — not because the parser is wrong, but because nobody can
  check it, and it cannot go stale visibly.

  🔶 **The version is deliberately not asserted.** `docs/regulatory/CONFORMITY.md`
  had long claimed *v1.2* with no recorded source; EN 18219 names 1.6.0:2022; the
  parser has been diffed against neither. Naming one would trade an invisible gap
  for a false claim. The crate's module documentation now states the requirement,
  both candidates, and that the question is open, and the three unsourced *v1.2*
  assertions are marked accordingly.

- **Three published schema versions cite regulation wrongly, and a published
  version can never be rewritten.** Known errata are now recorded in the module
  documentation of `dpp_domain::schemas`, beside the table that embeds the
  versions — not in a repository document, because the note has to reach a reader
  who vendored this crate from crates.io and has nothing else to consult.

  `battery/v2.0.0` cites *"Annex XIII §6"*. **Annex XIII of Regulation (EU)
  2023/1542 has four sections and no §6**; dismantling information is point 2(c).
  Corrected from `v2.1.0` onward.

  `battery/v2.6.0` cites the marking requirements to Art. 13(4) alone, and states
  that `hazardSymbol` is not an Annex XIII point 1(q) item. **Corrigendum C4
  (OJ L, 10.4.2026) moved point 1(q) from "Article 13(3) and (4)" to "Article
  13(4) and (5)"**, which brings the Cd/Pb symbol inside it. Art. 13 splits at the
  verb — paragraphs 1–3 label, 4 and 5 mark — so the corrected text is the
  coherent reading of a point whose own words are "the marking requirements". Both
  descriptions were right when written; the act moved underneath them. The
  `BatteryData` field documentation is corrected, and the published schema keeps
  its text with an erratum.

  `textile/v1.1.0` and `v1.2.0` describe `allergens` as *"contact allergens …
  REACH Annex XVII entry 72 (e.g. certain disperse dyes, chromium VI, **nickel in
  accessories**)"*. **Nickel is not in entry 72** — nickel release in prolonged
  skin contact is entry 27, a separate and older restriction, so this is
  structural rather than a stale-consolidation question. And *"contact allergens"*
  mischaracterises the entry: Appendix 12 is predominantly a **CMR and PAH** list,
  of which only chromium VI and C.I. Disperse Blue 1 are sensitisers, so the
  description asks an operator for a narrower and differently-aimed class of
  substance than the entry restricts.

  ⚠️ Every erratum is a **field description**. None is a constant, threshold or
  enumerated category, and nothing branches on any of them, so no validation
  behaviour changes in any version. A wrong *constant* would not be an erratum —
  it would need a new schema version.

- **The additive-only rule for persisted structs was enforced but never written
  down.** `schema_compat.rs` failed a build that broke it and `LensRegistry`
  offered the sanctioned way around it, but the rule itself appeared in no
  document — so it was learned by hitting a red test, for a rule whose failure
  mode is other people's stored data.

  New `docs/architecture/PERSISTED-SHAPES.md`, linked from the docs index and
  summarised in `CLAUDE.md`. It states which types are covered, what additive
  means, when a lens and a schema-version bump make a non-additive change legal,
  and why "pre-1.0 breaking changes are free" does not transfer to a type whose
  old values are already on disk and cannot be recompiled.

  Two things it records that were not previously written anywhere, both of which
  have already been got wrong:

  - **The lens escape hatch covers `productGroupData` and never the envelope.**
    `schema_version` is scoped to the product-group sub-object; envelope fields
    are deliberately never lensed, because an envelope transform gone wrong
    corrupts every product group at once instead of one. So for the envelope,
    additive-only is not a preference — it is the entire protection.
  - **A field in the signed public view has two compatibility surfaces.** A
    stored document can be rewritten by the node that owns it, so refusing to
    read it is a good, visible failure. A *fetched* document belongs to another
    operator and is signed, so it can never be rewritten — and refusing it is
    reported by the verification walk as a malformed reference, which the
    evidence dossier grades as an integrity violation. Judged from the stored
    surface alone, a change can look safe while making one node accuse another of
    tampering over a version difference.

  Also records, rather than glosses, that the frozen-fixture tripwire gives the
  **envelope no coverage at all**: the fixtures are product-group-data-shaped and
  the surrounding envelope is a literal written in the current shape, which is
  precisely the "regenerated fixture agrees with the present by construction"
  failure the same file warns about. That is why both envelope renames to date
  passed a green test run.

- **Both `COMPLIANCE-PIN PENDING` markers in the product-lineage architecture
  note are pinned against the Official Journal text**, and one of them was
  holding back a value list that was wrong.

  Pinned: the second-life sentence is **Art. 77(7)** (OJ L 191, 28.7.2023,
  p. 73); the status values are **Annex XIII point 4(c)** (p. 109); the four
  operations are defined at **Art. 3(29)–(32)** (p. 27).

  The unpinned status list read *"original use, re-used, repurposed,
  remanufactured, approaching end of life"*. The Regulation says `'original'`,
  and **"approaching end of life" does not occur anywhere in its text** — the
  fifth value is `'waste'`. Encoding the list before pinning it would have
  shipped a status value that does not exist in EU law.

  Reading Art. 77(7) in full also settled the four open questions the note
  carried. Its second subparagraph gives the waste transition its three named
  recipients (producer, producer responsibility organisation under Art. 57(1),
  waste management operator under Art. 57(8)) and mandates **no** new passport;
  Art. 77(8) gives the only termination the article states, after recycling, so a
  predecessor consumed by a second-life unit stays `Published`.

  Two consequences are recorded for the unbuilt phases: Annex XIII point 4 is the
  legitimate-interest tier, so a product-life status field is
  `Disclosure::Individual` and must not default to the public view; and because
  the waste transition changes status on a record that continues, such a field
  cannot be create-time-only.

  §4 is reconciled with what the code actually enforces. It claimed the lineage
  edges are "create-time by construction"; the invariant the argument supports is
  *immutable once signed*, and the draft window — where a bill of materials is
  assembled before there is any signature to break — is legitimate and already
  relied upon. The section now states the exception with its condition attached,
  and records that the draft-only guard sits in a caller rather than at the trait
  boundary.

- **Two architecture docs reached into another repository's internal layout.**
  The product-lineage note carried a full module path for the verification walk,
  and the architecture overview carried a source directory for the registry
  adapter. Both now describe the substance and drop the pointer.

  Not a disclosure — the platform repo is public, and naming it is deliberate
  and stays. The problem is coupling: this crate is meant to stand alone, and a
  reader of it on crates.io needs none of those paths to understand the port
  boundary. A pointer into a layout this repo does not control is also one this
  repo cannot keep correct.

- **The contributor guide's own rule said the thing that caused the confusion.**
  Its private-material section opened "This repository is public and published
  to crates.io. Others in this project are not", and concluded that naming any
  sibling "discloses that it exists". Both are false — several siblings are
  public, and this repo names one of them in six other places including that
  same file's commit rules. Read as written, the rule forbade what the rest of
  the repo does, and it framed every cross-repo reference as a secrecy problem.

  The section now separates the two rules it had merged: **secrecy**, which
  covers non-public repositories and says to check visibility rather than guess
  it, and **independence**, which is why this crate avoids outward pointers even
  to public siblings — a consumer vendoring it from crates.io must not need one
  to make sense of it. The path prohibition is kept and now states which rule
  carries it, so a reader knows whether they are looking at a disclosure or a
  coupling defect.

  Four stale module paths corrected in passing, all left over from the tier
  ladder that flattened `dpp-domain::domain::*` to `dpp-domain::*`: three in the
  product-lineage note, and one in the conformity note that was wrong twice over
  — `dpp_domain::domain::identity` names a tier that no longer exists and a
  module that never did. `Audience`, `Disclosure` and `PASSPORT_FIELD_DISCLOSURE`
  are `dpp_domain::disclosure`.

### Fixed

- **Two product groups declared product categories no act defines.** `aluminium`
  and `textile` now declare none, and the `("aluminium", "productionRoute")` row
  is gone from the drift guard's table.

  Aluminium listed `primary`, `secondary-recycled` and `mixed` — three of the
  seven `ProductionRoute` variants, its `productionRoute` schema enum verbatim.
  How the metal was made is a different axis from what the product is. Textile
  listed `apparel`, `footwear` and `home_textile`; the textile schema has no
  enum-valued property at v1.0.0, v1.1.0 or v1.2.0, so all three were values
  nothing could set and nothing could validate. Both acts are unadopted, so
  neither group has a category axis to declare yet. Each manifest's `notes`
  records what was removed and why, so the next reader does not restore it.

  **The aluminium case was checked and passing.** `CATEGORY_ENUM_PROPERTY`
  carried a row pointing the drift guard at `productionRoute`, so the guard
  confirmed those values were legal — of the wrong property. A guard aimed at
  the wrong axis is worse than no guard, because it reports the axis as
  verified.

  New `every_product_group_declaring_categories_is_cross_checked` closes the
  direction the existing guard cannot run. That table's own header used to say a
  group absent from it "is simply not cross-checked", naming textile as the
  example — so absence was a documented, silent opt-out, and textile had spent
  it. Absence is now available only to a group that declares no categories.

  **It does not close the aluminium case**, and the limitation is measured
  rather than assumed: put the row back and both tests pass. Completeness
  catches *nothing checks this group*; it cannot catch *this group is checked
  against the wrong property*, which needs something that knows which property
  is a group's category axis.

  `DATA-MODEL.md` §3.4 holds the same fact a third time and was missing
  `construction` (`product_family`) and `detergent` (`product_type`), both of
  which do carry a category field. Added, with a note that three
  hand-maintained lists of one fact is two too many.

- **The ELV passport date was four years early, and the manifest was right to
  refuse to record it.** `elv-2026-1738.json` carried no passport date at all,
  noting that the only figure available — "two years after entry into force" —
  came from a secondary source and had not been read out of the OJ text.

  It has now been read. **Art. 13(1): "From 1 September 2032, each vehicle placed
  on the market shall have a Digital Circularity Vehicle Passport".** The
  secondary source's ≈August 2028 matches the Regulation's *general* application
  date under Art. 59(2), not the passport obligation. Recording it would have put
  a passport duty on the calendar four years early.

  Three further corrections to the same manifest: the instrument is the **Digital**
  Circularity Vehicle Passport, and "digital product passport" appears **zero**
  times in the Regulation — it is a differently-named instrument, not an ESPR
  DPP; it amends **four** acts rather than two (Regulations (EU) No 168/2013,
  (EU) 2018/858, (EU) 2019/1020 and (EU) 2023/1542, each on its own date); and
  the vehicle-category scope is staged from 2029 to 2031 if a vehicle product
  group is ever modelled.

- **An Art. 8(4) exemption was indistinguishable from silence.** The battery
  plugin computed `Art8Phase::ExemptSecondLife` and then discarded it down the
  same branch as `NotCovered`, emitting nothing at all.

  Absence of a recycled-content finding is not a statement. It is what a battery
  outside Art. 8, a battery meeting every minimum share, and a battery nobody
  assessed all look like, and an exemption an operator has to infer from silence
  is one they cannot show an authority. An exempt battery now carries
  `battery.recycled_content.exempt_second_life`, pointed at `/batteryStatus`,
  naming the article that excuses it and the status the carve-out was read from.
  `NotCovered` keeps its silence: a category that was never in scope has no duty
  whose absence needs explaining.

  The wiring had no test at the plugin boundary either. `art8_phase_for` was
  covered in `dpp-rules`, but nothing checked that the plugin reads
  `batteryStatus` at all, that `waste` and `original` are not Art. 8(4)
  operations, or that an unreadable status does not excuse the duty. Four tests
  added, one of them a control proving the fixture reports a shortfall without
  the status — without it the other three would pass against a plugin that
  assessed nothing.

  Also corrected: `Art8Phase`'s doc said *"Four outcomes"* while the enum has
  five, in the one paragraph whose job is explaining why they are not collapsed.

- **`TransferReason` modelled three of the four second-life operations
  Reg. (EU) 2023/1542 Art. 77(7) names.** `preparation for repurposing` had no
  variant, so a transfer performed for that reason could only be recorded as one
  of the other three — mislabelling which operation the OJ text says occurred,
  in the field a registry receives.

  `TransferReason::PreparationForRepurposing` added, with its `ALL` entry and the
  wire form `preparationForRepurposing`. Additive on a `#[non_exhaustive]` enum,
  so no consumer breaks.

  The boundary between the two repurposing operations is the **waste status of
  the input**, not the actor: Art. 3(30) defines preparation for repurposing over
  "a waste battery, or parts thereof", Art. 3(31) defines repurposing over "a
  battery, that is not a waste battery". The architecture note had recorded it as
  a difference of actor, which the text does not say.

  This does not resolve the standing question in `docs/regulatory/COMPLIANCE.md`
  about whether the second-life operations belong on `TransferReason` at all. It
  completes the set so that whichever way that falls, all four fall together.

## [0.19.0] - 2026-08-27

### Breaking

- **A signed ruleset bundle must now also be *applicable* and *current*, not
  merely authentic.** *(Breaking: `verify_bundle` takes a fourth argument, an
  `AcceptancePolicy` carrying the caller's clock and the manifest in force.
  `VerifiedRuleset` is renamed `RulesetAcceptance`, its fields are private
  behind `manifest()`, `content()` and `provenance()`, and it is built either by
  `verify_bundle` or by the explicitly-named `RulesetAcceptance::unverified_baseline`.
  Two new `RulesetError` variants, `NotYetEffective` and `Superseded`.)*

  A signature is a statement about **origin**, and it is permanent by
  construction — it stays valid as long as the key does. Verification checked
  only authenticity and content integrity, so two things a signature cannot say
  went unsaid:

  - `effective_date` was in the signed manifest and **never read**. A bundle
    whose rules take effect next year was adopted the moment it arrived.
  - **There was no rollback protection.** No monotonicity check, no expiry. An
    older, perfectly-signed bundle displaced a newer one, so anyone able to serve
    bytes could pin a node to superseded rules without forging anything. This
    module's own premise is that currency is verifiable; nothing verified it.

  Currency is measured on `effective_date` rather than `bundle_version`, because
  versions are publisher-chosen strings and ordering `"2026-Q3.1"` against
  `"2026-Q3.10"` lexicographically puts the tenth release before the second. The
  effective date is already signed, already a point in time, and already the
  thing the ordering means. Equal dates are accepted — a republish at the same
  effective date is a correction, and refusing it would leave no way to ship one.

  Applicability is reported before currency, so a future-dated bundle is refused
  as `NotYetEffective` rather than `Superseded`: one tells the caller to hold the
  bytes and re-offer them, the other to discard them.

- **`RulesetAcceptance` no longer claims an invariant it did not hold.** As
  `VerifiedRuleset` its doc read *"Only constructible via `verify_bundle`, so
  holding one is proof it verified"*, while every field was public and the type
  was not `#[non_exhaustive]`. The one production consumer built one directly —
  a node with no configured channel seeds itself from compiled-in defaults that
  have no signature to check. That is the honest default, not a misuse; the
  fault was a type asserting something a reader downstream could not rely on.
  `provenance()` now answers it, and `unverified_baseline` is named so the
  decision reads as a decision at the call site.

- **`art8_phase_for` takes the Art. 8(4) second-life carve-out.** *(Breaking: a
  third argument, `Art8SecondLife`, and a new `Art8Phase::ExemptSecondLife`.)*

  Art. 8(4) disapplies Art. 8(1)–(3) to batteries prepared for re-use, prepared
  for repurposing, repurposed or remanufactured that were already on the market.
  It was not modelled, so a remanufactured battery was reported as bound by
  minimum shares the Regulation removes. The battery plugin reads the carve-out
  off `batteryStatus` — Annex XIII point 4(c), whose closed set already names the
  three qualifying operations — and treats an absent status as *not* exempt,
  because wrongly excusing a duty is the error an authority finds later.

  **Art. 8(4) is not Art. 10(4).** Art. 8(4) requires prior placement relative to
  the *operation*; Art. 10(4) relative to the *obligation dates*. So a battery
  placed in 2033 and remanufactured in 2035 is exempt from Art. 8 and not from
  Art. 10. Modelling them as one test would have made one of the two wrong.

- **A `$ref`'d definition now carries its disclosure classes to every path that
  refers to it, which is what finally makes a shared leaf name classifiable per
  position.** *(Breaking in effect rather than in signature:
  `ProductGroupAccessPolicy::field_disclosure` gains a key per referring path for
  every property declared inside a `definitions` / `$defs` block. Existing keys
  are unchanged and no shipped class moves. Code that *inspects* the map will see
  more entries than before.)*

  Path keys shipped without reaching the case they were built for. Every shared
  leaf in this crate's schemas lives in a definition: battery's
  `materialComposition` is `$ref`'d from `anodeMaterial`, `cathodeMaterial` and
  `electrolyteMaterial`, and `criticalRawMaterial` from `criticalRawMaterials`.
  Definitions were walked at the root and kept bare-leaf keys, so `name` and
  `casNumber` still collapsed to one key each and still merged to the most
  restrictive class — the collision path matching was meant to remove. Writing
  `anodeMaterial.name` produced bare `name` and changed nothing.

  Local `$ref` pointers are now followed, and the target is recorded at the
  referring path. `anodeMaterial.name` and `criticalRawMaterials.name` are
  distinct keys, so one may be `Restricted` while the other stays `Public`.

  **The bare-leaf key is kept as well, deliberately.** The walk descends
  `properties`, `items`, `additionalProperties`, the three combinators and
  `$ref` — not `patternProperties`, `if` / `then` / `else`, `not` or
  `dependentSchemas`. A definition referred to from one of those gets no
  referring path, and dropping its leaf would send the field to
  `default_disclosure`, which is `Public`. Keeping it means an unreachable
  reference over-applies rather than under-applies, and since a referring path
  always outscores the one-segment leaf, the floor never overrides a position
  that was named.

  A cyclic `$ref` cannot loop the collector: the pointers on the current descent
  are held and one already there is not re-entered. Self-reference and mutual
  reference are both covered by tests, which fail by hanging rather than by
  asserting if the guard is removed.

  **No shipped class moves.** Only `materialComposition.weightPct` (battery) and
  the `svhcSubstance` / `criticalRawMaterial` fields (electronics, furniture,
  mattress, toy) are non-public inside a definition, and no product group
  declares one leaf in two definitions with different classes — so there was no
  live collision to resolve, and every declared class still resolves to itself
  across every version of every product group.

  Also fixed alongside it: `additionalProperties` subschemas were walked carrying
  the map's own path. A map's values sit one segment deeper under a key the
  document chooses, so that recorded a key no document could match and the field
  would have fallen to the `Public` default. They restart at the empty path and
  keep bare-leaf keys. Latent — every `additionalProperties` in the shipped
  schemas is `false`.

- **`DigitalLink` reads all sixteen GS1 Digital Link primary keys, not only the
  GTIN.** *(Breaking: `DigitalLink.gtin`, `.variant`, `.batch`, `.serial` and
  `.tpcsn` are no longer fields. `primary_key: PrimaryKey` and
  `qualifiers: Vec<(String, String)>` replace them; the old names are methods
  returning `Option`.)*

  GS1 marks sixteen AIs as Digital Link primary keys — `00` (SSCC), `253`
  (GDTI), `401` (GINC), `414` (party GLN), `8003` (GRAI), `8004` (GIAI), `8013`
  (GMN) and the rest. `DigitalLink::parse` looked for `01` and reported every
  other one as `MissingGtin`: *"URI is missing the '/01/' GTIN segment"*.

  That was a statement about the sender's link, and it was false. A partner
  sending an SSCC-keyed link is conformant; we were the side that could not read
  it. Reporting it as a malformed link sends the investigation to the wrong side
  of the integration, and it is the *"we reject, GS1 accepts"* direction the GS1
  oracle's own header calls the quiet one — interoperability lost with no error
  ever logged.

  Which AIs may open a path, and which qualifiers each accepts, is now read from
  the vendored GS1 Barcode Syntax Dictionary rather than encoded in the parser.
  A qualifier is validated against the key the path actually opened on, so AI
  `22` — which qualifies a GTIN and not an SSCC — is refused on an SSCC path.

  **Only the GTIN comes back validated, and the API says so.** `PrimaryKey::Gtin`
  holds a check-digit-verified [`Gtin`]; the other fifteen are length-checked
  and nothing more, reachable only through `PrimaryKey::unvalidated_value`. That
  asymmetry is deliberate: most of these declare a `csum`, but what the check
  digit covers differs per key — AI `8003` is `N1,zero N13,csum [X..16]`, so it
  covers a middle component rather than the value, and AI `8013` uses
  `csumalpha`, a different algorithm. Implementing those from the shape of a
  dictionary line, without the specification defining each, is the invented
  detail this crate refuses elsewhere, and a check wrong in the permissive
  direction is worse than none because it reports a validation that never
  happened. A caller cannot reach one of those values without writing the word
  `unvalidated`.

  *Migration:* `dl.gtin` becomes `dl.gtin()`, returning `Option<&Gtin>` since the
  key may not be a GTIN. `dl.serial`, `.batch`, `.variant` and `.tpcsn` become
  methods returning `Option<&str>`. Constructing a link literally now sets
  `primary_key: PrimaryKey::Gtin(g)` and a `qualifiers` list in path order.

  The GS1 oracle corpus gains the other primary keys. It could not carry them
  before: it asserts agreement with GS1 in both directions with no mechanism for
  a known disagreement, so a conformant link we refused would have failed the
  job rather than recorded a gap. The cases and the support had to land together.

- **The `domain` module is dissolved and every module in `dpp-domain` moves.**
  *(Breaking: every `dpp_domain::domain::…` path is gone, and `ports::` no longer
  re-exports model types. Migration below. No compatibility re-exports were
  added.)*

  `domain/` held 65 of this crate's 106 source files behind a name that says
  nothing, so nothing in it had been *chosen* to be there. Its children are now top-level
  modules and `docs/architecture/CODE-LAYOUT.md` §1 gives each one a tier in an
  eight-tier ladder that imports may only point up, with two tripwires holding
  the code to it.

  **The general case is that a module kept its name and rose one level**:
  `dpp_domain::domain::error` is `dpp_domain::error`, and the same for
  `passport`, `status`, `product_group`, `transfer`, `seal`, `compliance`,
  `eol`, `graph`, `lint`, `field_error` and `validation`. Five paths changed by
  more than that:

  - `domain::gtin` and `domain::commodity_code` are `identifier::gtin` and
    `identifier::commodity_code` — the GS1 and CN vocabulary is gathered into
    one leaf whose only dependencies are `serde` and `thiserror`.
  - `domain::gtin::gs1_check_digit` is **not** at `identifier::gtin`. Both
    `Gtin` and `Gln` use it, so it sits at their nearest common parent in a
    private module; reach it at the crate root as `dpp_domain::gs1_check_digit`.
  - `domain::product_identity` is `product`.
  - `domain::identity` is split: `Audience` and `Disclosure` are in
    `disclosure`, `PassportCredential` in `credential`.
  - `ports::compliance::passthrough_registry` is the top-level `passthrough`.

  **`ports/` no longer re-exports model types.** `SealedEnvelope` and the rest of
  the seal value types are at `seal::`, and `ComplianceResult`,
  `ComplianceStatus`, `ComplianceFinding`, `ComplianceError` and
  `ComplianceErrorKind` are at `compliance::`. The traits, the registries and the
  ghosts stay under `ports::` — as do `SealPort`, `GhostSeal`,
  `ComplianceRegistry` and `ComplianceStrategy`. Both shims carried a doc comment
  saying they existed "so existing paths keep resolving", which is a second path
  to the same type, and a second path is what let a composition-tier module
  import the boundary tier in the first place. `ports::identity_port` and
  `ports::plugin_host_port` also lose the stutter: they are `ports::identity` and
  `ports::plugin_host`.

  **Nothing was removed** — no public item present before this change is absent
  after it. The only additions are `validation::validate_passport` and the
  `ProductGroupPayload` trait with its twelve implementations. Every schema,
  instrument manifest and product-group manifest is byte-identical.

  **The one behavioural change: `Passport::validate` no longer runs the schema
  pass.** That pass needed the versioned registry, and through it `jsonschema`
  and a blocking HTTP client, so an aggregate could not state its own invariants
  without a network stack in its dependency tree. `validate` still checks every
  field invariant it always did and is now wasm-clean — the
  `#[cfg(not(target_arch = "wasm32"))]` inside it is gone and the method means
  one thing on every target. **A caller that wants both halves must move to
  `validation::validate_passport`**, which runs the field invariants and then
  the JSON Schema and cross-field rules. A companion test fails if the
  dependency creeps back. Relatedly, `validation::rules` is available on
  `wasm32` for the first time: the module carried a blanket gate because *one*
  submodule needs `jsonschema`, and the pure rule adapters were being withheld
  for no reason of their own.

  **The break is deliberate rather than hidden.** Compatibility re-exports would
  leave two ways to reach every type, which is the condition this change exists
  to end — and the two paths above that a mechanical rewrite gets wrong
  (`gs1_check_digit` and `passthrough_registry`) fail loudly at compile time
  precisely because no shim absorbs them.

- **`UnsoldGoodsReport` is rebuilt to the format its implementing act
  prescribes, and unsold-goods schema `v1.0.0` is removed.**

  Two acts adopted on 9 February 2026 govern this disclosure, and the previous
  model predated both. **Commission Implementing Regulation (EU) 2026/2** (CELEX
  `32026R0002`), made under ESPR Art. 24(3), binds the disclosure's visual
  presentation and content to its **Annex I** (Art. 2(1)) and delimits categories
  by **CN code** — first two digits, or four for the products of its Annex II
  (Art. 3). **Commission Delegated Regulation (EU) 2026/296** (CELEX
  `32026R0296`), made under Art. 25(5), sets out the closed list of ten
  derogations from the destruction prohibition, and Annex I note (h) makes that
  list the disclosure's reason vocabulary.

  Almost nothing survived. The period is a **financial year** with both endpoints
  rather than a free-text quarter, because Art. 1 scopes the duty to the
  undertaking's own financial year and gives it 12 months from the year's end.
  Categories are CN chapters or headings rather than words like `"apparel"`. The
  disclosure gained the Annex I header — legal-entity name, EUID or another
  officially recognised identifier, and standalone versus consolidated with its
  undertakings listed — a repeating body of lines with unit counts, a
  packaging-included flag and per-figure estimate marking, a six-way waste
  treatment split, and the two narrative rows for measures taken and planned.

  `UnsoldGoodsReason` and `UnsoldGoodsDestination` are gone. The reason list is
  now `DiscardReason`, whose ten variants are Art. 2 points (a) to (j); the old
  variants were ours, and two of them — `EndOfSeason` and `OverProduction` —
  named commercial circumstances that are not derogations at all, so a
  disclosure using them asserted a lawful destruction the act does not permit.
  The single destination is replaced by `WasteTreatmentSplit`, in which **total
  destruction is derived and never stored**: Annex I note (i) defines it as
  recycling plus other recovery plus disposal, which leaves preparing-for-reuse
  and unknown outside it.

  **Schema `unsold-goods/v1.0.0` is deleted rather than migrated.** No lens can
  carry a document forward from it — a financial year is not derivable from
  `"2026-Q2"`, a CN code is not derivable from `"apparel"`, a percentage split is
  not derivable from one destination, and the reason lists share no member. Every
  field would have had to be invented. This is safe only because nothing has ever
  been stored under it.

  Also changed as a consequence: a passport in the `unsold-goods` group no longer
  requires an envelope `commodity_code` within ESPR Annex VII scope. **Art. 24's
  disclosure duty and Art. 25's destruction ban have different scopes** — the ban
  reaches Annex VII's apparel and footwear, the disclosure reaches discarded
  unsold consumer products generally, as 2026/2's own Annex II shows across 45 CN
  headings. The old check rejected every lawful disclosure outside those two.

  **`dpp-rules`' unsold-goods surface moves with the model**, and a consumer of
  that crate sees the break there rather than here. `UnsoldGoodsLintInput` loses
  `as_of_year`, `as_of_month`, `reporting_period`, `destination`,
  `destruction_justification`, `operator_name` and `volume_kg`, and gains
  `lines`, `consolidated_undertaking_count`, `measures_taken_len` and
  `measures_planned_len`. The five lints that read the departed fields —
  `reporting_period_in_future`, `reporting_period_format_implausible`,
  `volume_kg_implausibly_large`,
  `destruction_justification_without_exempt_destination` and
  `operator_name_missing_for_third_party_destination` — are replaced by the
  single `lint_unsold_goods` entry point, and
  `unsold_goods::annex_vii::product_category_matches_heading` is removed with
  the Annex VII scoping it enforced.

- **A product group's disclosure classes stop at its own payload.** *(Breaking:
  `ProductGroupAccessPolicy` gains `envelope_disclosure` and the schema-derived
  `field_disclosure` is now scoped; `disclosure_for_key` takes a
  `DocumentScope`; `filter_by_audience` filters a **whole passport**, and a bare
  product-group payload needs `filter_by_audience_in_scope`.)*

  The filter classified every key by bare name at every depth, against a policy
  built from the product group's schema. Those names describe the contents of
  `productGroupData`, so applying them to the passport envelope meant a product
  group could reclassify an envelope field by declaring a property of the same
  name. It did: an envelope timestamp called `recordedAt` was stripped from every
  public battery projection, because the battery schema declares its own
  `recordedAt` as individual-tier data (Annex XIII point 4). The redacted
  document then failed to deserialise, which is the only reason anyone noticed —
  the same collision on a field the reader does not immediately need would have
  gone missing in silence.

  **Verified against every product group and audience before and after.** The set
  of redacted paths is byte-identical across all thirteen product groups and all
  three audiences, except the one envelope path that should never have been
  redacted. Leaf matching *within* a scope is unchanged and still
  path-insensitive, so a generic name is still a poor thing to restrict.

  ⚠️ **Callers filtering a bare payload must say so.** The root scope cannot be
  inferred — a payload and an envelope are both JSON objects — and filtering a
  payload as an envelope applies none of its product group's classes, serving
  every restricted field in it. That failure compiles and returns a plausible
  body, so it is guarded by a test that asserts an Annex XIII point 2 field is
  absent from the public bytes, and that test was confirmed to fail when the
  scope is wrong.

- **A passport records the acts it was issued under.** *(Breaking: two new
  `Passport` fields, `applicableInstruments` and `granularity`;
  `PASSPORT_WIRE_KEYS` goes 32 → 34. Both default on deserialise, so a stored
  document without them still reads.)*

  `applicableInstruments` is a `Vec<InstrumentRef>` — each entry naming an
  instrument and whether it was resolved from the catalog or asserted by the
  operator. It is **recorded at issuance and never recomputed**, for two
  reasons: the law that governs a product is the law at placing on the market,
  and there is no function to recompute the set with. A horizontal act can reach
  a product whose product group no catalog models, so any "refresh" would
  silently narrow the set to whatever the catalog happens to know — dropping
  exactly the entries a human had to supply. It is therefore in
  `PROTECTED_PATCH_FIELDS` and absent from `RETENTION_MUTABLE_FIELDS`;
  corrections go through supersession.

  `granularity` is `Option<Granularity>`, and `None` is the honest value for
  every product group today: ESPR Art. 9(2)(d) delegates model/batch/item to
  acts that do not exist yet. It is deliberately not defaulted to `Item` — that
  is the EU registry's operational position, not a level any act has set — and
  it finally gives the long-orphaned `granularity` column a writer.

  ⚠️ **Found while building this, and worth knowing independently:** the access
  filter classifies nested keys **by name, not by path**, against a policy built
  from the *product group's* schema. `InstrumentRef` first carried a
  `recordedAt`; battery's schema declares its own `recordedAt` as
  individual-tier data, so the envelope field inherited that class and was
  redacted out of every public battery projection, leaving a document that no
  longer deserialised. The field was redundant — the set is written once, at
  issuance, so every entry's timestamp equalled the passport's own `createdAt` —
  and is gone. A test now asserts no key `InstrumentRef` emits collides with any
  product-group schema. The underlying name-vs-path weakness is untouched and
  applies to any envelope field with nested keys.

- **`sector` is gone. The concept is `product group`, which is what EU law calls
  it.** *(Breaking: every public name and both wire keys change. `Sector` →
  `ProductGroup`, `SectorData` → `ProductGroupData`, `SectorDescriptor` →
  `ProductGroupDescriptor`, `SectorCatalog` → `ProductGroupCatalog`,
  `SectorAccessPolicy` → `ProductGroupAccessPolicy`, `DppSectorPlugin` →
  `DppProductGroupPlugin`, `validate_sector_data` →
  `validate_product_group_data`, `redact_sector_data` →
  `redact_product_group_data`, and so on for every `sector`-bearing item.
  Module `domain::sector` → `domain::product_group`. Manifests move from
  `sectors/` to `product-groups/`. The ten plugin crates are renamed
  `sector-*` → `product-group-*`, changing their Wasm artifact names and the
  `plugin` binding in every manifest.)*

  **Wire format:** the passport key `sector` becomes `productGroup` and
  `sectorData` becomes `productGroupData`; the `ProductGroupData` discriminant
  tag changes from `"sector"` to `"productGroup"`. Frozen schema-compat fixtures
  are unaffected — they store the untagged payload.

  ESPR defines **product group** (Art. 2(5)) and uses it throughout; "sector" is
  not a term of art anywhere in the Regulation, and the mismatch was the root of
  a catalog that mixed product groups with horizontal obligations, a
  classification axis borrowed from a different regulation, and an entry
  asserting an obligation that does not exist. No deprecated aliases: two
  spellings in circulation is the exact problem the catalog exists to prevent.

  One survivor, deliberately: `dpp-vocab`'s `Layer::Sectoral` keeps its name. It
  describes an *external standards body's* scope — GS1 Rail is a sectoral
  vocabulary — which is a different sense of the word and not an ESPR concept.

- **`SectorDescriptor` no longer carries any law.** *(Breaking: `status`,
  `regime`, `legalBasis`, `dppAppliesFrom`, `retentionYears` and
  `retentionYearsBasis` are removed from the descriptor and from every sector
  manifest; `Regime` is deleted; `SectorCatalog::in_force`, `provisional`,
  `is_in_force`, `retention_years` and `retention_years_basis` are gone.)*

  Migrate to `InstrumentCatalog`: `is_in_force(key)` becomes
  `determinable_for(key)`, which returns the `(act, binding)` pairs a
  determination may be made under rather than a boolean — a determination is
  always made under a named act, and a caller that only learns "yes" cannot say
  which act it is asserting against. `retention_years(key)` becomes
  `retention_for(key)`, returning the maximum across applicable acts with its
  provenance. There is no replacement for `dppAppliesFrom` on a product group:
  ask `passport_required_for(key)` and `passport_due_for(key)`, which can now
  answer "an act binds this, and no act asks it for a passport".

  Every one of the removed fields was singular, which asserts that exactly one
  act governs a product group. ESPR Art. 5(7) says otherwise and the Regulation
  has no precedence rule, so acts accumulate.

- **`electronics` and `unsold-goods` no longer claim a passport date, and their
  schemas say so in the file.** *(Breaking: both manifests lose
  `dppAppliesFrom`; their schemas gain a `NO PASSPORT OBLIGATION` marker.)*

  `electronics` carried `2025-06-20`, which is Reg. (EU) 2023/1670's
  **ecodesign** application date under Directive 2009/125/EC — neither that
  Regulation nor 2023/1669 contains the phrase "digital product passport", and
  their mechanism is EPREL, which ESPR Art. 9(4)(b) treats as an alternative
  *to* a passport. `unsold-goods` carried `2026-07-19`, the ESPR Art. 25
  destruction-ban date for large operators, from two articles containing no
  passport at all. Because `in_force` gated binding determinations, a node could
  assert compliance against an obligation that does not exist.

  The schema draft-marker gate asked only "is it in force", which for both of
  these is *yes*, so neither was flagged. It now asks two questions and has two
  markers: `DRAFT — NOT IN FORCE` where no act binds the product group, and
  `NO PASSPORT OBLIGATION` where an act binds it and none requires a passport.

- **Mattresses are their own product group.** *(Breaking: `mattress` is no
  longer a `productType` value in furniture v1.2.0, nor a furniture
  `productCategory`; new `Sector::Mattress`, `SectorData::Mattress` and
  `MattressData`.)*

  ESPR Art. 18 reads "furniture, including mattresses", and the 2025-2030
  working plan then selects the two separately, with different rankings and
  different indicative adoption years — so they will be regulated by different
  delegated acts on different timetables, and a passport cannot be governed by
  half of furniture's act. Furniture v1.1.0 is kept and still accepts
  `mattress`, so passports already validated against it remain readable. The new
  schema is furniture's field set with `productType` removed and **nothing
  added**: no delegated act exists, so any mattress-specific field would be
  invented rather than read.

- **The Digital Link URI parser reads GS1's dictionary, and the hand-written AI
  table is gone.** *(Breaking: `AI_TABLE`, `AiDescriptor`, `AiRole` and
  `ai_descriptor` are removed; two link shapes change verdict.)*

  Decoding element strings added a dictionary-derived AI table and left the
  five-entry hand-written one beside it, feeding the URI parser. Two tables for
  one fact drift; this removes the second. `qualifier_position` replaces
  `ai_descriptor` for the one thing the parser needed that the dictionary did
  not yet expose — where a qualifier sits among a primary key's sequences.

  Two verdicts change, both because the hand-written table was wrong:

  **Qualifiers from different alternative sequences are now refused.** GS1
  writes AI 01's qualifiers as `dlpkey=22,10,21|235`, and the dictionary's own
  header defines `|` as alternative sequences — a path uses `22,10,21` **or**
  `235`, never both. The hand-written table ordered them `22→1, 10→2, 21→3,
  235→4`, turning two alternatives into one ladder, so
  `/01/…/21/SN/235/TPX` parsed and round-tripped. A test asserted that URI and
  called it "the canonical ascending qualifier order"; `build()` emitted it
  whenever both fields were set. New error: `MixedQualifierSequences`.

  **A known data attribute in the path is refused as such, not as unknown.**
  The table held 5 of 224 AIs, so any other AI was rejected with
  `UnknownApplicationIdentifier` — including AI 99 `INTERNAL`, which is a real
  GS1 AI. It is still refused in a path, because GS1's grammar carries only the
  primary key and its qualifiers there and a data attribute belongs in the query
  string, but now with `DataAttributeInPath`, which says the true thing. An AI
  that is genuinely unassigned is still `UnknownApplicationIdentifier`.

  The distinction was adjudicated by GS1's engine rather than by us: an earlier
  revision accepted a path attribute and the oracle reported "we ACCEPT, GS1
  REJECTS" against a corpus entry added in this same change.

  A second primary key in one path is still `DuplicatePrimaryKey`, and now
  correctly so for all sixteen of GS1's primary keys rather than only a repeated
  `01`.

- **`PassportRepository` gains `find_by_gtin_any_status`.** *(Breaking: every
  implementor must add the method.)* The by-GTIN counterpart of the existing
  `find_by_id_any_status`, and it closes the same gap on the other public route.

  `find_published_by_gtin` folds a publication-policy decision into a lookup:
  its `None` means "no such GTIN" and "that GTIN resolves to a passport that is
  not published" at the same time, so a caller has nothing to branch on. That
  lookup backs the GS1 Digital Link route — the one a consumer reaches by
  **scanning the code on a product** — which therefore answers `404 Not Found`
  for a withdrawn passport where `410 Gone` is the recall signal. The by-id
  route already answers correctly, because it receives the passport and decides
  for itself, so the two public routes disagreed about the same passport and the
  disagreement fell on the consumer-facing one.

  The port describes storage; which lifecycle states are publicly visible is
  domain policy belonging to whoever answers the request. The new method returns
  the passport and lets the caller read `status`.

  `find_published_by_gtin` is kept rather than widened — it has non-public
  callers, and changing what it returns would silently alter them. Its doc now
  says a public route must not use it and points at the sibling.

  Migration: implementors add the method. `PgPassportRepo` drops the
  `status = 'active'` clause from the existing query; test doubles that return
  `Ok(None)` for the published variant can do the same here unless the suite
  exercises GTIN lookup.

- **`Gtin::parse` accepts the shorter GS1 forms and normalises them to
  GTIN-14.** *(Breaking: `parse` accepts inputs it previously rejected, and
  `as_str` may now differ from the string that was parsed.)*

  It accepted exactly 14 digits and rejected everything else as
  `InvalidFormat` — including a well-formed GTIN-13, which GS1 treats as the
  *same identifier*. A retail EAN-13 is the form an operator actually has in
  their product data, and feeding one to an importer produced an error reading
  as "your data is malformed" for a perfectly valid GTIN.

  GS1 defines GTIN-8/12/13 as right-aligned within a 14-digit field, zero-filled
  on the left, so `3801234567898` and `03801234567898` name one trade item.
  Padding is lossless for the check digit — it is computed from the right with
  alternating weights, so a leading zero contributes nothing. `parse` now
  accepts 8, 12, 13 and 14 digits and stores the canonical 14.

  Lengths GS1 does not define (9, 10, 11, 15+) are still refused: padding one
  would invent an identifier rather than restate a known one. A wrong check
  digit or a non-digit character is refused exactly as before — normalisation is
  not leniency.

  Migration: `as_str` now always returns 14 digits, so downstream comparisons
  stay exact and callers can drop their own padding. Note that `PartialEq<str>`
  compares against the **canonical** form — `Gtin::parse("3801234567898")` is
  equal to `"03801234567898"`, not to `"3801234567898"`. Compare two `Gtin`
  values rather than a `Gtin` against a raw input string.

  `Gln::parse` is unchanged: a GLN has no shorter forms, so its exact-13 rule is
  already right.

- **A transfer's second proof is named for what it is: the node's attestation,
  not the incoming operator's signature.** *(Breaking:
  `TransferRecord::to_signature` and `TransferNotification::to_signature` are
  renamed to `node_acceptance_attestation`; the wire key changes from
  `toSignature` to `nodeAcceptanceAttestation`. Stored documents are unaffected —
  `#[serde(alias = "toSignature")]` keeps the old key readable, and a test pins
  that a chain written before the rename still reports `is_complete()`.)*

  The incoming operator holds no key on the node recording the handover, so
  nothing in that record can be signed by them. What was stored under
  `to_signature` is a JWS over the same `signing_payload()`, produced by the same
  key that produced `from_signature`, at the moment the acceptance step ran.
  The payload is RFC 8785 canonical, the JWS header carries no nonce or
  timestamp, and Ed25519 is deterministic — so the two values are byte-identical
  in the managed single-node model. The second carries one bit, that the
  acceptance step ran, which `completed_at` already carries with a timestamp.

  That was a deliberate design decision and is unchanged. What was wrong was the
  name, because the name is what travelled: a `to_signature` field reaching a
  registry notification reads as evidence that both parties authorised the
  handover, and no node can state that about a counterparty whose key it does
  not hold.

  The doc comments now also say where the authority actually sits. Implementing
  Regulation (EU) 2026/1778 **Art. 6a** transfers a registered passport between
  actors whose identity is verified by eIDAS means under its **Arts. 4-5**, and
  **Art. 5(3)** closes that registry to everyone else. A chain of `did:web`
  identifiers is not evidence of that standing, so `TransferChain` is documented
  as an auditable local record of what the node was told — not proof of who
  holds the obligations.

  **Migration:** rename the field at each construction and read site. No data
  migration is required; a document written under the old key still reads, and
  serialisation now emits only the new one.

- **Every public error enum is `#[non_exhaustive]`.** *(Breaking: a downstream
  `match` on one of these without a wildcard arm no longer compiles. Add `_ =>`.
  Affects `AasError`, `CalcError`, `DigitalLinkError`, `EuRegistryErrorKind`,
  `JadesError`, `PluginError`, `RegistryValidationError`, `RulesetError` and
  `UpcastError`.)*

  Ten of this workspace's public error enums already carried the attribute and
  nine did not, so this is the convention being applied consistently rather than
  a new position.

  The cost of the gap is measurable in this very release: `DigitalLinkError`
  gained `DataAttributeInPath` and `MixedQualifierSequences`, and because the
  enum was exhaustive those two additions are themselves breaking changes —
  2 of the 36 findings `cargo semver-checks` reports against 0.18.0. An error
  type grows every time a new failure becomes describable, so without this every
  future error case forces a breaking release and the pressure is to smuggle new
  conditions into existing variants instead.

  Applied to error enums only. `PrimaryKey`, `DocumentScope`, `Granularity` and
  `Assessability` stay exhaustive on purpose — those are closed choices where
  making a caller handle every case is the point, not an accident.

- **Passport redaction moves to the access layer, never serves a proof, and
  follows the passport's own schema version.** *(Breaking: the inherent
  `Passport::redact` is gone; call `dpp_domain::access::redact_passport(&passport,
  audience)`. The `catalog` argument is gone with it. It no longer returns
  `jwsSignature` to an authority, nor `seal`, `publicJwsSignature` or
  `disclosureSignatures` to anyone.)*

  **Why it moved, which is why the bug existed.** `Passport` sits below the
  access layer on the tier ladder, so an inherent `redact` could not reach
  `filter_by_audience` without pointing an import down the ladder. It therefore
  grew its own redaction — a second implementation of a compliance-critical rule
  with nothing proving the two agreed, and they did not. Rule 0 now enforces
  what it previously only implied: the layout tripwire rejected the shortcut when
  this fix first tried to take it.

  **The leak.** `PASSPORT_FIELD_DISCLOSURE` listed four fields, and everything
  absent from it defaulted to `Public`. `seal`, `publicJwsSignature` and
  `disclosureSignatures` were all absent, so a public view carried all three.
  The last is the damaging one: those are *attached* compact JWS, so each embeds
  the full redacted body for its own audience — handing an anonymous reader the
  `public+restricted+individual` entry hands over the restricted payload itself,
  base64url-encoded, not a signature over it.

  **Why a disclosure class could not fix it.** `jwsSignature` *was* classified,
  as `Conformity`, and that was also wrong: an authority received it attached to
  a body with individual-item data already removed, so it covered bytes that
  reader was never given. A class chooses *which* audiences see a field, and the
  correct answer for a proof is none of them. New `PASSPORT_PROOF_FIELDS` records
  the four, and redaction removes them unconditionally, last, so nothing can
  reintroduce one by classing it public. They are *also* classed `Conformity` as
  defence in depth, so a consumer driving `filter_by_audience` directly with
  `passport_default()` fails safe rather than open.

  **Version pinning.** `redact` resolved its policy through the catalog's single
  unversioned disclosure map, which `access::policy` already documents as
  deprecated: a passport's signatures are frozen over the redaction that produced
  them, so filtering by whatever that map says *today* applies rules that may
  postdate the signature, and one reclassification breaks verification for every
  published passport at once. It now resolves
  `ProductGroupAccessPolicy::for_schema_version` against the passport's own
  `schemaVersion`. The correct version was never the caller's to supply, so the
  parameter is gone rather than corrected — with no parameter there is no way to
  pass the wrong one.

  **Fail-closed has no audience-shaped hole.** An unknown product group, or a
  known one at a schema version this build does not carry, reduces
  `productGroupData` to its `productGroup` tag for *every* audience, including an
  authority. Previously an authority received the full payload on the reasoning
  that it may see every class anyway; that confuses "entitled to every class"
  with "entitled to fields whose class is unknown". Envelope classes still apply,
  because they are version-independent.

  **The tripwire.** A name list is how `seal` came to be missed, so a longer name
  list would have the same failure mode one iteration later.
  `passport_every_wire_key_is_classified` fails the build unless every key in
  `PASSPORT_WIRE_KEYS` appears in the disclosure table, the proof list, or an
  explicit allowlist carrying the reason it is safe for everyone — and it fails
  in reverse too, so a stale entry for a removed field cannot mask a re-added
  one. Alongside it, `no_audience_receives_any_proof_field` and
  `no_proof_payload_survives_anywhere_in_a_served_view` assert the property
  across all three audiences, the second by searching the serialised document so
  a proof reintroduced under any name or nesting still fails.

- **One audience redaction, and the AAS projection stops disclosing `batchId` to
  the public.** *(Breaking: `redact_product_group_data` is removed. Its callers
  should use `access::filter_by_audience_in_scope` with a version-pinned policy,
  or `access::redact_passport` for a whole passport. The public AAS Environment
  no longer carries `batchId` as a `specificAssetId` or as a submodel
  `Property`.)*

  **The removal.** `redact_product_group_data` matched keys with an exact
  `HashMap` lookup, never recursed past the top level, and retained anything
  unlisted. So a restricted field that was nested, differently-cased, or simply
  absent from the descriptor map was served — three of the defects the access
  filter exists to prevent, in a function whose name invited use. Nothing but its
  own tests still called it.

  **The leak it was hiding was somewhere else.** Auditing every audience path
  turned up three implementations of "resolve a policy, filter, apply the
  backstops", and they had drifted:

  - `dpp-aas::mask` carried a guard the others lacked — dropping any
    `productGroupData` key the declared schema version does not declare. A key
    nobody classified falls to the policy default, `Public`; the version-pinned
    policy is safer than the catalog map in every respect but that one, where it
    under-applies. Under-applying disclosure is a leak.
  - `dpp-aas::mask` also resolved its policy with `for_schema_version` alone,
    whose `envelope_disclosure` carries only the universal conformity names. The
    passport-level classes were never folded in, so **every envelope field they
    govern fell to the public default in the AAS projection while being stripped
    from the JSON view.** `batchId` is `Restricted`; the same passport disclosed
    it as AAS and withheld it as JSON.

  `redact_passport` now owns policy resolution, the filter, both backstops and
  the proof strip, and `dpp-aas::mask` calls it. The unclassified-key guard moves
  with it, so it applies everywhere rather than on whichever surface someone last
  thought about.

  **What the committed AAS fixtures show.** Regenerating them removes `batchId`
  from every product group's public Environment — as a `specificAssetId` and as a
  submodel `Property` — and changes nothing else. Zero additions across twelve
  fixtures, 120 deletions. That diff is the whole behavioural effect.

  **Migration.** A consumer relying on `batchId` in a public AAS Environment was
  relying on a disclosure defect and must present a credential for it. A caller
  of `redact_product_group_data` moves to `filter_by_audience_in_scope`, which
  needs a `ProductGroupAccessPolicy` — build it with `for_schema_version` against
  the passport's own `schemaVersion` rather than the catalog's current map, or
  the filtering will not match the rules the passport's signatures were frozen
  over.

- **Disclosure classes are recorded and matched by path, so one leaf name can
  mean different things in different places.** *(Breaking in effect rather than
  in signature: `ProductGroupAccessPolicy::field_disclosure` keys change from
  bare leaf names to dotted paths for every nested property. A hand-built policy
  keyed by leaf still works — a bare leaf is a one-segment suffix — but code
  that *inspects* the map by leaf name will no longer find nested entries. New
  `disclosure_for_path`; `disclosure_for_key` and `disclosure_for_field` are
  unchanged and delegate to it.)*

  Matching was by normalized leaf name at any depth, which meant a leaf carried
  **one** class for the whole document. Battery declares `name` and `casNumber`
  under both a restricted `materialComposition` and a public
  `criticalRawMaterials`; the collector merged the collision with
  `most_restrictive`, so restricting one restricted its twin. That redacts
  Annex III content the public passport is legally required to carry, and
  **over-redaction is not the safe direction when the public view is an
  obligation**.

  The workaround was to put the restriction on the enclosing object and let the
  filter drop the whole subtree. Enforcement was never wrong; what was missing
  was the ability to classify a nested field on its own terms.

  Now a policy key is a **path suffix** and the most specific match wins.
  `materialComposition.name` governs only that position; a bare `name` still
  matches at any depth as the weakest match, so every policy written before this
  behaves exactly as it did. Ties at equal specificity still resolve to the most
  restrictive class, keeping the verdict deterministic across `HashMap`
  iteration order.

  Only `properties` adds a path segment. Array `items` and the
  `allOf`/`anyOf`/`oneOf` combinators describe the same position their parent
  does, and an array index is not a segment either — which matches the filter,
  where `criticalRawMaterials[0].casNumber` classifies as
  `["criticalRawMaterials", "casNumber"]`. `definitions`/`$defs` are reached by
  `$ref` from somewhere the walk cannot see, so they restart at the root and keep
  bare-leaf keys.

  **The fail-closed fallback.** A caller that knows only a leaf name cannot
  supply a path, and a lookup that simply missed would return the default —
  `Public` — for restricted data. So a longer policy key still matches on its
  final segment at the weakest specificity, and ties there take the most
  restrictive class. An under-specified question gets the conservative answer;
  the filter, which always has the real path, gets the precise one.

  Scope is unchanged and still enforced: a product group's classes do not reach
  the passport envelope however precisely they are written.

  **No shipped schema changes class.**
  `every_declared_property_resolves_to_its_own_class` walks every version of
  every product group and asserts each declared `x-disclosure` resolves to
  exactly itself — a direct check on real data, since a class that moved would be
  a leak or an over-redaction invisible in a diff of the matcher.

  It replaces `no_schema_declares_one_field_name_in_two_classes`, which is
  removed. That gate rejected a schema declaring one leaf in two classes — a
  proxy for the limit this change removes, and now an obstacle to using the
  expressiveness it unlocks. The replacement is strictly stronger: it catches a
  wrong class rather than the shape that used to cause one.

### Added

- **The third Annex I substance restriction — lead in portable batteries.**
  Regulation (EU) 2023/1542 Annex I entry 3: no more than **0,01 % lead** by
  weight in portable batteries **from 18 August 2024**, with portable zinc-air
  button cells exempt **until 18 August 2028**. `dpp-rules` implemented the
  mercury and cadmium entries from the same annex and omitted this one, which is
  also the only one of the three carrying a date gate and a carve-out — so it is
  where an omission is least visible and most consequential.
  `lead_content_prohibited_for_portable` therefore takes the placing-on-market
  date and a zinc-air flag rather than a bare percentage.

- **A gate over schema prose: a regulatory claim must name what it rests on.**
  Every other gate step in this repo reads Rust. Nothing read a `description`
  string, and every recorded instance of a fabricated regulatory claim in this
  project has been in prose or data — including two electronics descriptions
  that asserted an adoption date, an effective date and a phase-two date **for
  an act that does not exist**, and shipped to crates.io.

  The full prose audit is what made the rules non-arbitrary. Every defect it
  found was one of two shapes: a bare assertion with no citation, or a citation
  that did not hold. Every description carrying a checkable citation checked out,
  without exception. Four rules encode that:

  - an `Annex`/`Art.` citation must name its act by number, in the schema's
    **root** description or in the citing description itself;
  - every act number cited must resolve to the instrument catalog or to an
    explicit inventory of acts cited but not modelled, each with a reason;
  - schema prose must not state a passport applicability date at all — that
    belongs in `crates/dpp-domain/instruments/`, where it carries a `basis`;
  - any other date claim must name its act in the same description.

  It cannot check that a citation is *true* — that needs the OJ text and a
  reader. It checks that one is present, well-formed, and points at an act this
  crate knows, which turns the next audit from research into a lookup.

- **`InstrumentKind::Implementing`.** The catalog could name a delegated act but
  not an implementing one, and Impl. Reg. (EU) 2026/2 is the second kind. The
  Treaty distinction is real — a delegated act may supplement or amend
  non-essential elements of the basic act, an implementing act only lays down
  uniform conditions for implementing it — so recording one as the other would
  assert a power it does not have. Both kinds carry a `parent`.

- **`CnCategory`**, the combined-nomenclature chapter (2 digits) or heading (4)
  a disclosure line is filed under. Deliberately *not* `CommodityCode`, which is
  a product's own 6/8/10-digit classification: substituting one for the other
  files a whole chapter's goods under a single article.

- **Impl. Reg. (EU) 2026/2 and Del. Reg. (EU) 2026/296 in the instrument
  catalog**, both bound to `unsold-goods`, both `notRequired` — neither creates a
  passport. 2026/296 carries a **five-year** retention figure that is *not* a
  passport availability period: Art. 3 requires per-derogation documentation to
  be kept for five years after destruction and produced to a competent authority
  within 30 days.

- **A catalog of the legal instruments themselves, so a product group can be
  governed by more than one.** `InstrumentCatalog` holds one manifest per act —
  ten today, from ESPR and the Batteries Regulation to the two horizontal
  ecodesign acts that are still only announced — each carrying an
  `InstrumentKind`, an `InstrumentStatus`, the `PassportObligation` it imposes,
  and one `InstrumentBinding` per product group it reaches.

  `SectorDescriptor` carries a single `regime`, `status`, `dppAppliesFrom` and
  `retentionYears`, which asserts that exactly one act governs a sector. ESPR
  Art. 5(7) says otherwise: one delegated act may cover many product groups, a
  group-specific act may supplement a horizontal one, and the Regulation
  contains no precedence rule anywhere — so overlapping acts accumulate and
  each of those fields is a property of an *(act, product group)* pair.

  Bindings are held on the act rather than on the product group because an act
  can reach a group for which no manifest exists at all. That is not
  hypothetical: the Commission's preparatory analysis states that the horizontal
  requirements cover sets of products never shortlisted as product groups, and
  names light means of transport. There is therefore no total function from a
  product group to its applicable acts, and the catalog offers lookup over what
  has been recorded, never a derivation.

  `PassportObligation` is the state the previous model could not express:
  `Required` with an optional dated `ObligationDate`, `NotRequired` for an act
  that binds but has no passport article, and `DisplacedBy` for one whose
  information duty is discharged through another system under ESPR Art. 9(4)(b).
  With it, "these obligations bind today" and "no passport is owed" are
  separately representable, which they were not before. `DateBasis` marks every
  date `sourced` or `assumed`, generalising the `RetentionBasis` distinction —
  a date inferred from an ecodesign application date had been shipped as a
  passport date with nothing in the record saying so.

  Folds across an applicable set are unions, never precedence choices: retention
  is the maximum with assumption contagious, a passport is due on the earliest
  date any act fixes, and granularity is the most granular any act sets.
  `Granularity` is new and lives with the act, per ESPR Art. 9(2)(d), with
  `RegistrationGranularity` now converting from it rather than standing alone.

  **Additive and not yet wired** — `SectorCatalog` remains the record every
  component resolves against. Where the two disagree, a test pins the divergence
  set exactly, so a new one fails the build. It names four today, of which two
  are sector manifests asserting a passport date for an obligation no act
  imposes.

- **Every schema version this crate claims to support now has a frozen document
  proving it is still readable.** `tests/schema_compat.rs` holds one minimal
  sector-data fixture per `(sector, version)` the registry serves — 28 today —
  and asserts each still reads through `Passport::from_stored`, the path a node
  actually reads stored documents by.

  `Passport` and every `SectorData` variant are the literal on-disk shape of
  every passport a node has ever stored. A non-additive change to one does not
  break a consumer at compile time; it makes every already-written document of
  that shape undeserialisable the moment a node upgrades its pin — a runtime
  failure against data, per request, with no compile-time signal anywhere. That
  has happened, and downstream it took out reads for 244 of 276 passports.

  Three properties are checked: every declared version has a fixture (so adding
  a schema version fails until one is frozen), every fixture validates against
  the schema it was frozen for, and every fixture still reads today. Fixtures are
  written once by `just freeze-schema-fixtures` and never regenerated — one
  regenerated from the current schema would agree with it by construction.

  The gate was verified to fail: adding a required field to `TyreData` produced
  `tyre v1.0.0: missing field ...`.

- **The GS1 oracle corpus carries cases our own builder cannot produce.** It was
  generated entirely from `DigitalLink::build()` output, so it could only ever
  contain links we already emit — proving what we emit is valid GS1 while saying
  nothing about valid GS1 we refuse. That is the failure direction the corpus's
  own header names as the quiet one, and it was structurally invisible.

  Three hand-written entries now carry our verdict for GS1's engine to
  adjudicate: a path mixing two alternative qualifier sequences, a known data
  attribute following a qualifier, and a genuinely unassigned AI.

- **The mandatory-content publish gate can be previewed.**
  `Passport::check_mandatory_content` is now public, so a caller can ask whether
  a passport would clear the gate without attempting the transition.

  It was reachable only through `transition_to`, which meant the only way to
  learn the answer was to try. A dry-run consumer therefore reported on the
  checks it could reach and stayed silent about the one that most often refuses.

  `transition_to` calls the same function, so the preview and the refusal it
  predicts cannot drift, and it returns the same `DppError` — a consumer can
  render the preview byte-identically to the eventual refusal. A failure names
  every missing field at once, so one call is a complete answer.

  Being able to ask is not being able to decline: the gate still runs inside
  `transition_to`, and `status`/`published_at` remain unsettable by hand, so no
  path to publishing skips it. That property was the reason it was private, and
  it is unchanged.

- **The access-credential wire format is published, with the code to use it.**
  New `dpp_vc::credential::jwt` records the VC-JWT envelope contract and adds
  `sign_access_credential` and `authenticate_access_credential`.

  `DppAccessCredential` has no `proof` member, and that is correct under this
  envelope — the credential JSON is the payload of a compact JWS and the wrapper
  is external. What was missing was that this crate never said so. It published
  a complete-looking verification stack — the builder, `verify_credential_claims`,
  `verify_credential_claims_with_trust`, `check_revocation` — with no statement
  anywhere that the document must arrive signed, and no way to check one.

  That gap has a specific consequence. `verify_credential_claims_with_trust` asks
  whether a credential's `issuer` is trusted, and `issuer` is a string whoever
  produced the document chose. **Trust checking without signature verification is
  decorative**, so a consumer assembling a verifier from these parts got a stack
  that reads as authoritative and authenticates nothing.

  `authenticate_access_credential` establishes one thing: the document was signed
  by a key published in the issuer's DID document, and it names that document's
  subject as its issuer. It deliberately does *not* check the validity window,
  trust, or revocation — those stay in the composed verifiers, because running
  them first means acting on attacker-chosen fields, most obviously fetching a
  status list from a URL inside an unauthenticated document.

  The DID document is a **parameter**, not something the function fetches:
  resolving a DID is network I/O and this crate performs none. The caller
  resolves it from the credential's own `issuer`, and the function re-checks that
  binding against the document it was handed — so a caller that resolves the
  wrong document is refused rather than silently trusted. That check catches what
  a signature alone cannot: a credential correctly signed by A, verified against
  a document that carries A's key but is labelled B.

  `sign_access_credential` is the issuer's side, signing over the JCS canonical
  form so an issuer and a verifier cannot disagree about a document they both
  consider correct. Its doc states plainly that issuing is an authority's act,
  not a node's — a node signing its own access credentials has attested nothing
  to anyone.

  Ten tests, weighted to the refusals: tampered payload, `alg:none`, a document
  with no matching key, a document for a different DID carrying the right key, a
  correctly-signed payload that is not a credential, and structurally broken
  input. The two binding tests were each confirmed to fail with the check
  removed, and they fail for different reasons — one is caught by the signature,
  the other only by the issuer binding.

### Fixed

- **The second-life carve-outs were documented as a grandfather clause, and
  shipped that way.** The `placedOnMarketDate` doc and six battery schema
  descriptions said *"Art. 10(4) disapplies the performance duties to batteries
  placed on the market before they applied"*, dropping the article's first
  condition entirely.

  Art. 10(4) reaches only batteries **prepared for re-use, prepared for
  repurposing, repurposed or remanufactured**. A battery merely placed on the
  market early is not exempted by it — it is simply not yet caught by a paragraph
  that binds from a later date. Those are different mechanisms with different
  consequences, and the prose stated the exemption far wider than the act does.

  Found by reading Art. 8(4) and Art. 10(4) side by side while modelling the
  first. Worth recording that the schema-prose gate added in this same release
  **cannot** catch this: it is a well-formed citation to a real, catalogued act
  that says something other than the prose claims, which is exactly the limit
  that gate documents about itself.

- **The mercury and cadmium thresholds cited Art. 9.** Art. 9 is *Performance
  and durability requirements for portable batteries of general use* and says
  nothing about substances; the restrictions are **Art. 6** with the thresholds
  in **Annex I**. The values and their scopes were correct — mercury 0,0005 % for
  batteries generally, cadmium 0,002 % for portable batteries only — so only the
  citation moved. The same lines also cited Directive 2006/66/EC, which this
  Regulation repealed, as a co-source.

- **Twelve regulatory-prose defects, found by the gate above in descriptions
  that had already passed a full manual audit.**

  Six asserted a passport applicability date: `detergent` v1.0.0/v1.1.0 ("DPP
  mandate 2029"), `toy` v1.0.0/v1.1.0 ("DPP mandate 2030"), `furniture` v1.2.0
  and `mattress` v1.0.0 ("indicative delegated-act adoption 2028 / 2029"). These
  are the same shape removed elsewhere in the previous pass and were missed
  because that pass worked from the versions it had already opened. All six
  dates were already in the instrument catalog — `toy-safety-2025-2509` carries
  `2030-08-01` sourced, `detergents-2026-405` carries `2029-09-23`, and the ESPR
  binding notes record furniture 2028 and mattress 2029 as indicative — so
  nothing is lost by removing them from prose, which has nowhere to put a basis.

  Six cited REACH with no act number: `Art. 33` in `furniture` v1.0.0–v1.2.0 and
  `mattress` v1.0.0, `Annex XVII entry 72` in `textile` v1.1.0/v1.2.0. Now
  anchored to Regulation (EC) No 1907/2006. Both citations verified against the
  consolidated text: Art. 33 is the duty to communicate information on
  substances in articles "in a concentration above 0,1 % weight by weight (w/w)",
  and Appendix 12 to entry 72 does list disperse dyes, chromium VI compounds and
  nickel — so the substances named in the textile description are correct.

  **`toy` called Regulation (EU) 2025/2509 a *Delegated* Regulation.** The OJ
  header reads "REGULATION (EU) 2025/2509 OF THE EUROPEAN PARLIAMENT AND OF THE
  COUNCIL" — an ordinary legislative act adopted 26 November 2025, repealing
  Directive 2009/48/EC. A delegated act is made by the Commission under a
  delegation of power, which is a different instrument with a different amendment
  path, so this was not a naming quibble.

- **A textile passport stored under schema v1.0.0 could not be read at all.**
  The lens chain had no `1.0.0 → 1.1.0` step, so `upcast_str_toward` refused with
  `NoPath` and every such document was unreadable — while the catalog went on
  declaring v1.0.0 a supported version.

  The step needs no transformation: v1.0.0 and v1.1.0 declare identical
  `required` lists, v1.1.0 removes no property, and its sixteen additions are all
  optional. But a chain cannot cross a gap, so a document two versions behind
  could not reach the current version through a step that required no change.
  An identity lens closes it, and `1.0.0 → 1.1.0 → 1.2.0` now carries the
  document through the `countryOfManufacturing` rename that was always waiting
  for it.

  Found by the compatibility gate above, on its first run. Textile is the sector
  whose rename caused the original incident.

  `toward_still_refuses_a_gap_no_lens_touches_at_all` now builds its own
  synthetic gap. It had used textile 1.0.0 as a convenient example of an
  unbridged one, which coupled a test about the registry's refusal semantics to a
  gap in production data — so legitimately fixing that gap failed a test that was
  never about textile.

- **The transfer-of-responsibility article pin was stale, and it ships to
  crates.io.** `docs/regulatory/COMPLIANCE.md` concluded, on 2026-07-04, that no
  numbered transfer obligation exists. Implementing Regulation (EU) 2026/1778
  was published on 17 July 2026 — thirteen days later — and **Art. 6a** supplies
  one: a registered digital product passport "may be transferred to another
  verified economic operator or, where applicable, to a verified value chain
  actor that takes over the obligations from the previous actor ... from the
  date indicated for the transfer."

  The original finding was not wrong and is kept verbatim: it is still the
  answer for Regulation (EU) 2024/1781 itself, which establishes no transfer
  mechanism. What changed is that the registry implementing act does, at a
  different level — what moves is the *registration*, between **eIDAS-verified**
  actors whose status expires after at most three years (Art. 5(4)).

  Three bounds on what `domain::transfer` may claim follow, and the entry now
  states them: the registry is the authoritative record of who holds the
  obligations; Art. 5(3) closes that registry to everyone but verified actors,
  so it can never be a public reader's proof; and a `did:web` identifier is not
  evidence of verified-actor standing, so the transfer chain is a local record
  of what this node was told, not proof of who is responsible.

  Recorded alongside it: Art. 6a does not cover the product-lifecycle cases.
  **ESPR Art. 11(d)** requires a *new* passport created for a product that
  already has one to be **linked** to the original, and **Art. 2(16)** defines
  remanufacturing as producing "a new product" — so a remanufactured product
  gets a new linked passport (`Passport::parent_passport_ref`) rather than a
  transfer of the old one. Whether `TransferReason::Remanufacturing`,
  `::Repurposing` and `::PreparationForReuse` should exist at all is noted as an
  open domain question and deliberately left open here.

  Documentation only — no type or behaviour changes in this entry.

- **Two intra-doc links rendered as literal text on docs.rs.** The
  sector-to-product-group rename left `crate::product group::` and
  `super::product group::` — a space where the underscore belongs — in
  `Passport::redact`'s and `ProductIdentity`'s doc comments. A path containing a
  space is not parsed as an intra-doc link at all, so `cargo doc -D warnings`
  saw nothing to warn about and the text shipped as prose pointing nowhere. The
  second one also needed an absolute path: after the module layout changed,
  `super` from `crate::product::identity` no longer reaches `product_group`.

- **Schema descriptions asserted DPP mandate dates that no adopted act
  establishes, and four of them were checkably wrong.** Five product groups
  carried a forward-looking date in prose that ships to crates.io:

  | Product group | Asserted | ESPR Working Plan, indicative adoption |
  |---|---|---|
  | aluminium | `~2030` | **2027** |
  | furniture | `~2028-2031` | **2028** |
  | tyre | `~2029` | **2027** |
  | textile | `2025-2026` | **2027** |
  | construction | `~2028-2032` | not in that plan — unsourced |

  Verified against COM(2025) 187 final, the Ecodesign and Energy Labelling
  Working Plan 2025-2030, whose table column is headed *"Indicative timeline for
  adoption"*. Four of the five are wrong in both directions — aluminium three
  years late, textile two years early.

  Even the correct figures would not license the claim. "Indicative timeline for
  adoption" is when a delegated act is *adopted*, not when an obligation applies;
  a transition follows. So these are removed rather than corrected, and each
  description now points at the product group manifest, which is where an
  applicability date belongs and where it can carry a source. That is the pattern
  the electronics schema already used.

- **The electronics description conflated entry into force with application.**
  It said Regulations (EU) 2023/1670 and 2023/1669 were "in force since
  2025-06-20". Both say *"It shall apply from 20 June 2025"*, and both entered
  into force on the twentieth day after publication on 31 August 2023. Right
  date, wrong verb, and the two are legally distinct — the same conflation that
  makes a staged obligation look like it binds earlier or later than it does.

- **A battery field cited an Annex XIII point that does not cover it.** The
  chemical-symbol field cited *Annex XIII point 1(q)*, which is "the marking
  requirements laid down in Article 13(3) and (4)". The field's content comes
  from **Art. 13(5)** — the Cd/Pb symbol for batteries above 0,002 % cadmium or
  0,004 % lead — which point 1(q) does not enumerate.

  The description now cites Art. 13(5) for the content and states the
  relationship rather than implying membership: the symbol is not itself a point
  1(q) item, but travels with those markings, because 13(5) requires it to be
  printed beneath the separate collection symbol. The sibling field citing
  Art. 13(4) under point 1(q) was already correct and is unchanged.

  **Confirmed correct and left alone** in the same pass: Annex XIII points 1(a),
  1(h), 1(i), 1(j), 1(l), 1(n) and 1(o) against the OJ text of Regulation (EU)
  2023/1542, and Regulation (EU) 2023/1670 Art. 1(1)'s scope — which does
  enumerate exactly smartphones, other mobile phones, cordless phones and slate
  tablets, as the electronics schema claims.

  **Not verified, and deliberately not touched:** claims resting on Regulation
  (EU) 2020/740, Directive 2011/65/EU, Directive 2009/48/EC and Regulation (EU)
  2017/1132. Those primary texts are not held locally, and a summary site is not
  a source.

- **Two instrument dates corrected against the primary texts.**

  `detergents-2026-405`'s passport date carried `basis: assumed`. It is sourced:
  Regulation (EU) 2026/405's final article says *"This Regulation, with the
  exception of Article 4(3) and (4), shall apply from 23 September 2029"*, and
  Article 4 is *Biodegradability* — so the passport obligation is not among the
  exceptions and takes the general date. Flipped to `sourced`.

  `cpr-2024-3110` carried a passport obligation with **no** date. Regulation (EU)
  2024/3110 Art. 96 applies the Regulation from **8 January 2026**, and Arts. 75
  and 76 — the construction DPP system and the passport itself — are not among
  the articles Art. 96 excepts. Added as `sourced`, with two cautions recorded in
  `notes`:

  - It is **not** 8 January 2027. That is Art. 96's date for **Art. 92**, which
    is *Penalties*.
  - The obligation is not yet operable: Art. 75(1) requires the Commission to
    establish the DPP system by delegated act, and none has been adopted, so the
    article applies while the system it depends on does not exist.

  **`ecodesign-energy-labelling-mobile` was deliberately left without a date.**
  Regulations (EU) 2023/1670 and 2023/1669 both apply from 20 June 2025, but that
  instrument's obligation is `displacedBy: EPREL` — it mandates no passport, so
  it has no passport application date. Recording the ecodesign date there is
  precisely the error [`DateBasis`](crate::instrument::DateBasis)'s own
  documentation records: *"A date inferred from an ecodesign application date was
  shipped as a passport application date."*

  No type changed. The catalog already models a passport date with its
  provenance, and the ESPR bindings already carried each product group's
  indicative adoption year — textile 2027, furniture 2028, mattresses 2029,
  tyre 2027, aluminium 2027, steel 2026 — every one of which matches COM(2025)
  187 final. The schema prose was contradicting data the catalog already held
  correctly.

- **A tyre noise class was stated one boundary out.** The description said class
  `C` is "at or above limit". Regulation (EU) 2020/740 Annex I Part C bands it as
  A ≤ LV−3, LV−3 < B ≤ LV, C > LV — so a tyre measuring **exactly** the limit
  value is class B, not C. The description now carries the three bands and names
  the boundary explicitly.

  Verified in the same pass and left unchanged: 2020/740 applies from 1 May 2021
  and repeals Regulation (EC) No 1222/2009 with effect from the same day; fuel
  efficiency and wet grip are both graded on an "A to E" scale, so the schema's
  emphatic "NOT the old A-G scale" is right; C1/C2/C3 are cars, vans and
  heavy-duty vehicles; Directive 2011/65/EU is RoHS; Directive 2009/48/EC is the
  Toy Safety Directive and does require CE marking; and Directive (EU) 2017/1132
  Art. 16 does establish the unique company identifier the unsold-goods schema
  cites for the EUID.

## [0.18.0] - 2026-08-19

### Added

- **A JAdES conformance oracle.** `just jades-oracle` (and the `jades-oracle.yml`
  workflow) generates a real JAdES-B-B signature and hands it to the European
  Commission's own AdES reference implementation, DSS, asking what it is. It
  asserts DSS reports form `JAdES` at level `JAdES_BASELINE_B`.

  Every Rust test of the module checks output against **our own reading** of
  ETSI TS 119 182-1. That reading cites every clause it relies on, but a test
  built from a transcription agrees with the transcription — including wherever
  the transcription is wrong. This is the one check that is not circular.

  It asserts nothing about **trust or qualified status**, and it should not: the
  artefact is signed under a self-signed certificate generated by the test, so
  DSS reports it untrusted, correctly. Supplying our own certificate as a trust
  anchor would turn a structural check into a self-congratulatory one.

  Kept out of `just check` and `just ci` deliberately — it needs a JVM and
  Maven, and `cargo build --workspace` succeeding with zero infrastructure is a
  property this project states publicly. Same reasoning as the AAS loader
  oracle, and the DSS version is pinned for the same reason its dependency is.

- **A mechanical Table 1 conformance checker** in the JAdES tests, applying every
  B-B rule to one artefact at once rather than one rule per test. Exercised over
  20 header/payload combinations including empty, non-UTF-8, multi-byte and
  64 KiB payloads — and itself checked by six cases that each break exactly one
  rule, because a conformance checker nobody has watched fail might be asserting
  nothing.

- **`dpp_crypto::jades` — JAdES-B-B signature construction (ETSI TS 119 182-1
  V1.2.1).** JAdES is an AdES format built on JWS, and its scope covers
  **qualified electronic seals** under Regulation (EU) No 910/2014. So a
  qualified seal does not have to be a document-format container over bytes — it
  can be a JWS, and this builds one.

  **Two-phase, because the signer is somewhere else.** `prepare()` yields the
  signing input (and a SHA-256 of it); a remote provider signs; `assemble()`
  produces the compact form. That seam is what makes the sealing provider
  replaceable: asking a provider to *produce* a JAdES only works with providers
  that sell JAdES, whereas asking for a signature over a digest works with
  essentially all of them, because signing a hash is the one operation every
  remote signing service exposes.

  **It does not make a signature qualified**, and says so. Art. 3(27) makes
  qualified status a conjunction of certificate, creation device and trust
  service provider; none is a property of the assembled bytes. This produces a
  structurally conformant JAdES-B-B signature, and what it is worth depends on
  whose key signed it.

  Scope is B-B with an attached payload. Higher levels need a timestamp
  authority, revocation material or archival timestamps — external services, not
  format work. An attached payload forbids `sigD` (clause 5.2.8.1), and `sigD` is
  the only thing that forces `crit` (clause 5.1.9), so the output carries neither
  and **stays parseable by a plain RFC 7515 library** — V1.2.1 suppressed
  V1.1.1's blanket `crit` requirement for exactly that reason.



- **A GS1 syntax oracle over every Digital Link we build.** We wrote this GS1
  Digital Link implementation, and every test of it was written by whoever wrote
  the parser — so a shared misreading of the standard passes both. GS1 publishes
  the **GS1 Barcode Syntax Engine** (Apache-2.0), which implements the GS1
  Barcode Syntax Dictionary; a new job runs our URIs through it.

  `dpp-digital-link`'s `gs1_oracle_corpus` test emits 66 entries — every
  qualifier combination the builder produces (`01`, `22`, `10`, `21`, `235`),
  across four GTINs and both a bare and a path-prefixed resolver base, plus a
  `linkType` query string and a deliberately corrupted check digit — each
  carrying **our** accept/reject verdict. The oracle asserts agreement in both
  directions, because they fail differently: a link we accept and GS1 rejects is
  one we print on a product, and a link we reject and GS1 accepts is a
  conformant partner we refuse with no error ever logged.

  **CI-only, and never in a published crate's dependency graph.** The engine is
  a pinned npm package under `.github/scripts/`; no `Cargo.toml` changed, and
  `cargo build --workspace` still needs no Node and no native toolchain. `just
  gs1-oracle` runs it locally and skips the engine cleanly when npm is absent,
  so the Rust half still checks our builder against our own parser.

  Proves syntax, not semantics: it says nothing about whether a GTIN is
  allocated or a resolver answers, and supports no claim of GS1 certification.

- **`domain_concerns` — a drift tripwire over `dpp-domain`'s top-level modules.**
  It is the largest crate in the workspace, roughly three and a half times the
  next, and the hub everything else depends on — so it is the one most able to
  absorb a new capability without anyone noticing. Adding a concern now means
  editing `lib.rs` *and* the inventory in `docs/architecture/ARCHITECTURE.md`,
  which is the point at which somebody asks whether it belongs. Fails in both
  directions. Modelled on `ports_inventory`, which does the same for `ports/` and
  caught a real misfiling during this audit.

  The architecture record it replaces described `access` as the crate's "sixth
  top-level concern" while there were six others beside it — `compliance`
  predates that record and was never listed. Nothing failed, because a prose
  count has nothing checking it. The doc now names the concerns rather than
  counting them.


- **A retracted-claim tripwire in `dpp-vocab`.** When a record's `finding`
  retracts a claim, the retracted phrasing is listed in
  `a_retracted_claim_does_not_reappear_in_the_crates_prose` and the build fails
  if it comes back in the README or any doc comment. A companion test asserts the
  record behind each retraction still carries it, so the guard cannot pass
  trivially by the reason for it being edited away.

  Deliberately not a general prose checker: phrases are listed one at a time,
  because anything fuzzy enough to catch a paraphrase is fuzzy enough to fire on
  innocent text. It catches the exact claim returning by copy — which is the
  failure that has now happened twice.
- **`SectorData::other` refuses a non-object payload.** It accepted any
  `serde_json::Value`. `Serialize` stamps the `sector` tag onto the payload only
  when it is an object, so an array or scalar serialised **untagged** — which
  meant it did not round-trip, and, more sharply, that `dpp-aas`'s
  unknown-sector backstop returned early. That backstop keys off the tag, so an
  untagged payload was left to a policy whose default class is `Public`, and its
  contents would have been served to every audience.

  Only a Rust caller could construct one — deserialization needs the object to
  find the tag in the first place — so this was never reachable from the wire.
  Refusing here closes it at the only door it has.

- **`SectorData::other` now stores the payload with its tag**, matching what
  `Other::data` has always documented ("the full object, including its `sector`
  key") and what `Deserialize` produces. An untagged input previously built a
  value that serialised *with* the tag and deserialised back **unequal to
  itself** — the same value in two shapes depending on whether it had been
  through the wire yet. Found by a round-trip test written for the guard above.

- **`PassthroughBatteryStrategy` and `PassthroughTextileStrategy`** — the two
  `ComplianceStrategy` implementations `ports::compliance` has claimed the
  Apache-2.0 build ships since the trait was written. Neither existed. The trait
  had **zero implementors anywhere** — core, engine or plugins — nothing
  constructed one, and `PassthroughRegistry` implemented `ComplianceRegistry`
  directly, bypassing the per-sector seam entirely. A published trait documented
  as having two implementations that a reader cannot find is the same defect as
  a stale claim in prose, in code that ships.

- **`PassthroughRegistry` dispatches through the strategy trait**, with
  `register`, `empty` and `registered_sectors`. A sector with a registered
  strategy routes to it; every other sector takes a bare-passthrough fallback.
  An unregistered sector is **not** an error — the catalog is open by design, so
  `UnknownSector` here would make the registry the one closed part of a
  data-driven model.

  This is the granularity that makes the seam worth having: a proprietary tier
  computing a real battery determination still wants passthrough for the eleven
  sectors it does not model, and swapping the whole registry to get one sector
  means reimplementing dispatch for all of them.


- **Two gates on the emitted `@context`.** Every declared prefix must be ours or
  covered by a record whose `permits_emission()` holds; every compact term must
  expand to an IRI the register permits. The second is not implied by the first —
  declaring a permitted prefix and then coining a term under it is still a claim
  about that authority's vocabulary. A third test pins the `gs1:` prefix to the
  record's `namespaceIri` so the derivation cannot quietly become a copy again.

- **`dpp_vocab::OWN_JSONLD_NAMESPACE`** — the `https://schema.odal-node.io/dpp#`
  form the `dpp:` prefix expands into. `OWN_NAMESPACE` is a URN and cannot serve:
  a JSON-LD prefix is concatenated with the term, and `urn:odal-node:` + `sector`
  is not an IRI a consumer can use.

  `is_own` deliberately does **not** cover the new constant. It governs AAS
  `semanticId` values, where the URN form is the only one this project mints, and
  widening it to admit an `https://` prefix would put every `https://` semanticId
  one hostname away from being classified as ours — in the check whose whole job
  is to refuse exactly that.
- **Disclosure classes are now read from every depth of a schema, not only the
  top level.** `ProductGroupAccessPolicy::from_schema` walked the root `properties`
  map and stopped, while `filter_by_audience` classifies keys at **every**
  nesting depth. A property annotated `"x-disclosure": "restricted"` inside an
  object, an array's `items`, or a `definitions` block was therefore not in the
  policy map at all, fell to `default_disclosure` — `Public` — and was served to
  anyone.

  The author had done everything right: the annotation sat exactly where the
  constructor's own documentation says to put it, and it did nothing.

  **Nothing leaked.** Every nested property in the tree today sits under a public
  parent and was correctly public anyway; the differential check on this change
  compares all 28 embedded schemas across all three audiences and finds the
  served field set byte-identical. The defect was that annotating one correctly
  would not have helped.

- **An ambiguous field-name lookup no longer depends on hash order.**
  `disclosure_for_field` matches after normalization but the map is keyed by
  literal name, so `jwsSignature` and `jws_signature` can both answer one
  lookup. It returned the first match found by `HashMap` iteration — unspecified,
  and reseeded per map — so the same policy could answer `Conformity` on one
  call and `Public` on the next, in one process. It now considers every match
  and keeps the **most restrictive**. No embedded schema could reach this; a
  hand-built policy could.


- **`x-disclosure` on all 184 previously unannotated nested properties**, across
  19 schema files. Each carries the class the filter already applied, so the
  served output is unchanged for every audience.

  A nested property's class can only be more restrictive than public where its
  leaf name is globally unambiguous, and two constraints decide that. Within a
  schema, `name` and `casNumber` are shared between a restricted
  `materialComposition` and a public `criticalRawMaterials`. Across the
  document, a sector policy is applied to the **whole passport**, so a schema
  restricting `name` or `countryOfOrigin` would redact `materials[].name` and
  `materials[].countryOfOrigin` from the envelope — Annex III content that is
  public. In both cases the permissive class is recorded and the **enclosing
  object** keeps the restriction, which is what the filter already relies on.

  The second constraint was found by the committed AAS environment fixtures,
  which caught `countryOfOrigin` disappearing from the public electronics
  projection after a first pass had restricted it. Over-redaction is not the
  safe direction: it makes the public passport omit content the regulation
  requires it to carry.

  Expressing a restricted nested leaf whose name is shared needs a path-aware
  matcher. That is a larger change and is deliberately not here; the limit is
  now documented on `ProductGroupAccessPolicy` and enforced by a gate rather than
  left to be rediscovered.

- **Both disclosure gates walk the whole schema**, and a third rejects
  ambiguity. `every_property_declares_a_valid_disclosure_class` and
  `every_sector_version_yields_a_fully_classified_policy` now traverse nested
  `properties`, `items`, `additionalProperties`, `definitions`/`$defs` and the
  `allOf`/`anyOf`/`oneOf` combinators — the same tree the constructor reads,
  because a gate that walks a different tree is a gate over a different schema.
  `no_schema_declares_one_field_name_in_two_classes` fails the build when one
  name is declared in two classes, so the constructor's fail-closed tie-break is
  never reached by a shipped schema.

  The widened gate immediately found eight properties under `stateOfHealth`'s
  `oneOf` branches that the first pass of this change had missed.

- **`SealRequest` and `SealCapabilities` model the conformance level and the
  envelope**, not only the format and the mode. The CSC API carries three axes —
  `signature_format`, `conformance_level`, `signed_envelope_property` — and this
  port carried two.

  **The missing level is the one with teeth.** `AdES-B-B` is a bare signature;
  `AdES-B-LT` adds the certificates and revocation data a verifier needs to
  check the seal *after the signing certificate expires*. ESPR retention outlives
  certificate lifetimes comfortably, so a `B-B` seal on a passport is one that
  stops verifying well inside the period it must cover — and nothing in the port
  let a caller ask for better or notice they had not got it. The seal is bought
  once and the document is retention-locked, so it cannot be corrected later.

  `SealRequest::conformance_level` defaults to `BaselineLt` on the wire — the
  weakest level that survives certificate expiry. `can_produce` now checks all
  four axes, and `SealCapabilities::can_outlive_certificate_expiry` answers the
  operator-facing question directly. The conformance kit notes an adapter that
  cannot.

  `SealEnvelope` is modelled rather than assumed, because a qualified seal
  **can** be a JWS signature — JAdES (ETSI TS 119 182-1) is an AdES format built
  on RFC 7515 whose scope covers qualified electronic seals explicitly, and its
  `sigD` header spans the detached case too. Which shape is available is a fact
  about a provider's product menu, not about the law, and the two move
  independently.

- **The seal packagings are scoped to the formats that define them.**
  `SealEnvelope` carries all seven values the CSC API defines across formats —
  detached, enveloping, attached, parallel, enveloped, certification, revision —
  and `SealFormat::envelopes` says which belong to which, transcribed from the
  API's own per-format table. `SealFormat::admits` asks the question directly.

  It was a flat set of three, which was wrong in both directions. `Parallel` was
  absent altogether — the packaging for *two parties sealing the same passport*,
  a manufacturer's seal and a third party's beside it — and PAdES had no legal
  value at all, so no well-formed PAdES request could be built. Meanwhile
  `Enveloping` was offered for every format when it is XAdES's alone.

  `can_produce` now also refuses a format/envelope pair that **no** format
  defines, independently of what an adapter advertises, because that is a fact
  about the protocol rather than about any provider. An adapter listing a format
  and a packaging separately would otherwise read as offering their combination,
  and the first place anyone would find out is a rejected request to a QTSP — or
  an attestation packaged some other way. The conformance kit gains the matching
  rule: advertising a format while advertising none of its packagings makes that
  format unrequestable, and is now reported.

- **`ports::seal::conformance` — a kit that holds any `SealPort` to its own
  contract.** `SealPort::seal` says an implementation must refuse a profile it
  does not advertise. Until now that was a doc comment, and the only real
  adapter in the project does not honour it: it builds its envelope with a
  hardcoded format regardless of what the caller asked for, and never consults
  `SealCapabilities::can_produce`. A contract with one implementor that ignores
  it is weaker than no contract, because it reads as a guarantee.

  `check_seal_port` exercises five rules — an advertised profile is produced, in
  the format asked for; an unadvertised one is refused on **both** axes; no
  verdict is `TotalPassed` founded on `SealChecks::None`; a placeholder never
  satisfies `is_qualified_pass`. It returns a report separating **failures**
  (violations) from **notes**, because an adapter that cannot verify is not
  violating the trait — it is occupying a position an operator should be told
  about, and collapsing the two would force a choice between failing it and
  staying silent.

  The kit lives here rather than beside an adapter on purpose: the contract
  belongs to the port, so an adapter writing its own checks would be free to
  test the behaviour it happens to have. It cannot tell you a seal is
  *qualified* — that is a claim about a certificate, a creation device and a
  QTSP, none of it observable through this trait.

- **`SealVerification::passed` / `failed` / `indeterminate` / `placeholder`**,
  and **`is_coherent`**. The constructors take `SealChecks` rather than
  defaulting it, because what was verified is the whole content of a verdict and
  there is no safe default — guessing high overstates the claim, guessing low
  understates it. `is_coherent` rejects the one incoherent combination:
  `TotalPassed` over `SealChecks::None`, a pass with no referent, which is the
  exact shape of the worst defect this port could ship.

- **`SealFormat::ALL` and `SealMode::ALL`.** Both enums are `#[non_exhaustive]`,
  so a consumer cannot enumerate them — and the conformance kit must, in order
  to ask an adapter for a profile it does *not* advertise. A variant added later
  is deliberately not covered until it is added here on purpose.

- **`dpp_calc::recycled_content` — the Art. 8 minimum-recycled-share
  determination, with a ruleset and a receipt.**

  `dpp-rules` already held the thresholds, the phase dates and the comparison,
  and the battery plugin already called them. What it cannot produce — being
  `no_std` and zero-dependency by contract — is the part a notified body reads:
  a ruleset id and version, an `Effectivity`, a `RegulatoryBasis`, and a
  `CalculationReceipt`. Until now those four were available only to a two-term
  CO₂e sum that nothing calls, while the Art. 8 finding, which runs on real
  data, carried none of them.

  Two rulesets, and the difference between them is not only a date.
  `Art8Phase1Ruleset` (Art. 8(2), from 18 Aug 2031) is `closed` the day
  `Art8Phase2Ruleset` (Art. 8(3), from 18 Aug 2036) opens, so exactly one governs
  any date rather than the answer depending on table order — asserted by a test
  over five dates. And **Art. 8(2) never names LMT batteries**, so
  `resolve_recycled_content` gives them no Phase 1 row at all: an LMT battery
  placed on the market in 2032 resolves to `NotYetInForce { applies_from:
  2036-08-18 }`, not to Art. 8(2) with an empty shortfall list, which would
  report a rule as satisfied that never applied to it.

  The comparison is **not** reimplemented. `dpp-calc` now depends on `dpp-rules`
  and each ruleset delegates to that crate's phase function, so a threshold has
  one home whether it is reached from a Wasm plugin or from here — guarded by a
  test that runs both paths over a matrix of declared shares and asserts they
  agree, because a divergence would otherwise be invisible and would make an
  operator's finding depend on which door it came through.

  Both phases are `NotYetEffective` for a battery placed on the market today.
  That is the correct answer rather than a gap, and it is derived from each
  ruleset's own `Effectivity`, so it turns over on its own when the date arrives.

- **`sector-battery` now reads the two `dpp-rules` battery modules it never
  called.** Both were already reachable through `dpp-plugin-sdk`, which
  re-exports all of `dpp-rules`, and neither needed a new dependency.

  **The Commission's per-category data-point table.** A passport missing content
  its category makes mandatory is refused at first publish, by a gate private to
  `dpp-domain`. Nothing said so earlier, so an operator learned it by being
  refused. The plugin now reports it at create as **one** summary finding naming
  the absent fields — one per field would put dozens of advisories into a
  document that is stored, signed and served, and the publish refusal is where
  per-field precision is worth its size.

  **And the half of that table nothing checked at all.** `fields_not_applicable`
  had no callers anywhere: a field the guidance marks *"not to be
  filled/displayed"* — `carbonFootprintClass`, `dueDiligenceUrl`,
  `ratedCapacityAh`, and `capacityThresholdForExhaustionPct` on LMT and
  industrial batteries — published cleanly. A mandatory-fields check can never
  notice one, because it is looking for absence.

  **Annex VII Part A's two disjoint parameter sets.** `degradation.rs` had no
  callers either. An electric-vehicle battery reports state of certified energy
  and nothing else; stationary storage and LMT batteries report a five-parameter
  list. Declaring the wrong one is not a missing field, so nothing saw it.

  Portable and SLI batteries produce none of these findings: the guidance covers
  three categories and `dpp-rules` answers `Unknown` for the others rather than
  guessing. That hole stays open and stays deliberate.

### Breaking

- **`PassthroughRegistry` is no longer a unit struct.** It holds a strategy map
  now, so `PassthroughRegistry` as a literal no longer compiles — use
  `PassthroughRegistry::new()` (the two Apache-2.0 strategies registered) or
  `::empty()` (none, everything on the fallback). It also stops being
  `UnwindSafe`, because `Box<dyn ComplianceStrategy>` is not; a caller that held
  one across `catch_unwind` needs `AssertUnwindSafe`.

  Detected by `cargo semver-checks` as `unit_struct_changed_kind` and
  `auto_trait_impl_removed`.

- **`SealRequest` and `SealCapabilities` gain fields**, which breaks exhaustive
  struct literals. `SealRequest` adds `conformance_level` and `envelope`;
  `SealCapabilities` adds `supported_levels` and `supported_envelopes`. Both new
  `SealRequest` fields have serde defaults, so **the wire format is
  backward-compatible** — only Rust construction changes. Adding `..Default` is
  not available here; name the fields.

  Detected by `cargo semver-checks` as `constructible_struct_adds_field`.

- **`KeyStore::open` refuses a store that predates a current security property.**
  It previously accepted every legacy shape silently, which meant an attacker who
  could write the file could *choose* the weaker shape and be opened without
  complaint. The three shapes, each now named in the error:

  - **legacy SHA-256 KDF** — no salt, no iterations;
  - **no envelope HMAC** — every plaintext field unauthenticated, including
    `revoked`, which `dpp-vc`'s `did:web` builder reads to drop a compromised key
    from the published DID document. A store in this shape could have a
    revocation flipped back and a revoked key republished, undetected;
  - **unbound records** (pre-V4) — see below.

  **Nothing is stranded and nothing was removed.** `KeyStore::open_and_migrate`
  opens all three, upgrades them in place, and then re-opens *strictly* — so a
  migration that did not finish the job is reported rather than papered over. The
  legacy KDF is still there and still readable; what changed is that reaching it
  now requires a caller who asked for the migration door by name.

  Both production entry points in the platform already call `open_and_migrate`.
  Every remaining `KeyStore::open` call site creates a fresh store, which is
  written in the current format by construction.

- **Store format V4 binds each record's ciphertext to its own fingerprint** via
  AES-GCM associated data. Records previously carried no AAD, so a record's
  encrypted private key could be grafted onto another record's plaintext —
  its `verifying_key_hex`, its `fingerprint`, its `revoked` flag — and would
  decrypt cleanly. The envelope HMAC also catches that, and both are wanted: the
  HMAC covers the map in aggregate, the binding covers each record on its own,
  and a control that only works in aggregate fails differently from one that
  works per record.

  Bound to the **fingerprint**, not the map key. `archive_key` and
  `rotate_inner` copy a record to a new map key *without re-encrypting it*, so
  associated data derived from the map key would make every archived key
  undecryptable the moment it was archived.


- **`SealVerification` reports a three-valued verdict, not `valid: bool`.** AdES
  validation has three outcomes, not two: a seal passes, fails, or is
  **indeterminate** — verification did not fail, but there was not enough
  information to decide. That is the ordinary answer whenever material has to be
  fetched (revocation data unreachable, a timestamp not yet corroborated, a trust
  anchor unresolvable), and it is the one carrying the most operational meaning:
  *ask again later*, not *reject this passport*.

  A boolean could not hold it, and both collapses are wrong. Indeterminate
  reported as invalid marks a sound passport non-compliant; reported as valid
  claims a check that never completed.

  `SealIndication` names the three after the status indications in **ETSI EN 319
  102-1**, so a verdict maps onto one from any conformant validator without a
  translation step that could lose its meaning. `SealChecks` records *what was
  actually checked* — `SignatureOnly` and `FullValidation` are different claims,
  and previously `valid: true` from either was one value.

  **Migration.** Replace `v.valid` with `v.is_qualified_pass()` where the
  question is "may a compliance decision rest on this", which is almost always
  the question. It requires `TotalPassed` **and** `FullValidation` **and** not a
  placeholder — a named method because the easy mistake is reading a pass over a
  bare signature check against a self-signed certificate as a qualified seal.
  Match on `indication` directly only where the three outcomes genuinely differ.

  `GhostSeal::verify` now returns `Indeterminate` with `SealChecks::None` rather
  than `valid: false`: nothing about a placeholder is checked, so a negative
  verdict was one it had not reached either.

- **`dpp-registry`'s modules moved to the crate root**, so the paths are
  `dpp_registry::payload` rather than `dpp_registry::registry::payload`. The
  crate's `src/` held exactly one directory, named for the crate, and every path
  through it stuttered. A `src/` subdirectory is named for a concern that could
  have a sibling; a single-concern crate puts its modules at the root with only
  `lib.rs` above them.

  **Most consumers are unaffected.** Every type was already re-exported at the
  crate root and the root re-exports are unchanged, so `use dpp_registry::
  RegistryStatusCode` — the form the README documents — is untouched. Only an
  import naming the `registry` module explicitly needs the segment dropped.

  Deferred once on the grounds that a path rename should not spend a breaking
  release of its own. It is not spending one here: the release was already
  breaking.

  Detected by `cargo semver-checks` as `module_missing`, `enum_missing` and
  `struct_missing` — all three naming the old nested path, none naming a type
  that stopped existing.

- **Every serialisable type in `dpp-calc` now uses camelCase on the wire.**
  Field names change across the crate; `LifecycleStage`'s *values* move with them
  (`raw_materials` → `rawMaterials`), and `Effectivity`'s struct-variant fields
  via `rename_all_fields`.

  The crate was snake_case throughout, against a house convention of camelCase
  everywhere a value reaches a database column, an API response or an event
  envelope. The sharpest case is `CalculationReceipt`: it is embedded into
  `ComplianceResult::receipt`, which lands inside the passport document — itself
  camelCase, persisted to JSONB, signed and served — so a receipt would have been
  a snake_case island inside it.

  This had to change now rather than later. The field names feed `input_hash`,
  `output_hash` and `canonical_bytes_for_signing`, so the shape locks the moment
  the first receipt is issued. None has been.

- **`ComplianceStrategy::compute` and `ComplianceRegistry::compute` now take the
  governing-law date.** Both gain a trailing `law_in_force_on: Option<NaiveDate>`.

  A strategy that computes anything must first decide *which rule applies*, and
  that is a function of the date the product was placed on the EU market — never
  of today's. Given only the payload, a strategy would have to read a clock, and
  would then answer differently on a Tuesday in 2031 than it did the day before,
  for a product that had not changed. Every determination this crate can make is
  phased: Art. 8(2) from 2031, Art. 8(3) from 2036, Art. 10(5) from a date that
  does not exist yet.

  `Option`, because the date is a declaration a passport may omit, and `None` is
  a real answer with a real consequence — the governing rule is undetermined. It
  is not licence to substitute the current date.

  **Migration:** pass `passport.placed_on_market_date` at each call site. Both
  passthrough strategies ignore the parameter and are unaffected in behaviour;
  they compute nothing, so there is no rule for them to select.

- **`Passport` carries `placed_on_market_date: Option<NaiveDate>`.** Additive on
  the wire (`skip_serializing_if`), but `Passport` is not `#[non_exhaustive]`, so
  **every struct literal must be updated**.

  It lived only on `BatteryData`, which made the governing law underivable for
  the other eleven sectors — and the triggering event is not sector-specific:
  ESPR attaches its duties at placing on the market for every product group, as
  do Regulation (EU) 2023/1542 Art. 7, 8 and 10 for batteries. It is envelope
  lifecycle data, like `published_at`, and unlike `published_at` it selects a
  rule.

  `BatteryData.placedOnMarketDate` stays — it is in released schemas — and
  `Passport::validate` now **refuses a passport whose two values disagree**. The
  date decides which law binds the product, so two answers is two different sets
  of obligations and nothing downstream could tell which was meant. It is not a
  duplicated *regulated* field: `placedOnMarketDate` is absent from the
  Commission's battery data-point guidance, so promoting it costs no Annex XIII
  coverage.

### Changed

- **The private-material scan is removed, with nothing replacing it yet.** Stated
  plainly because it is a reduction in protection: no check now looks for a leak
  into this public repository, and the rule it enforced still stands in
  `CLAUDE.md` section 6 as a matter of discipline alone.

  It was removed rather than fixed because its central mechanism was wrong. It
  worked from a denylist of things that must not be published — sibling
  repository names and the name of a non-customer — and that list lived in this
  public repository. The list was the disclosure: authoritative, enumerated, and
  more informative than any leak it caught. It exempted itself from its own scan,
  so it could not see that.

  What replaces it has to separate two problems the one script conflated.
  Structural leaks — a pointer into a private document, a reference to an
  internal decision record — are describable in the open and need no list.
  Party names are not, and a list of them cannot live here or in a secret this
  repository reads; that check belongs to a scanner run from where those names
  are already allowed to exist, over every public repository at once.

- **A passthrough result now carries the metrics the manufacturer declared**, for
  the two sectors with a strategy. `co2eScore` comes from `co2ePerUnitKg`
  (battery) or `carbonFootprintKgCo2e` (textile); textile also lifts
  `recycledContentPct` and `repairScore`. Previously every field was `null`.

  `compliance_status` is unchanged and still `PassthroughNoValidation`, and the
  result still carries no findings, no ruleset version and no receipt — nothing
  claims a determination was made. `ComplianceResult::co2e_score` is documented
  as "calculated **or** manufacturer-supplied", so this is the field being used
  as specified rather than a new claim.

  **Battery `recycledContentPct` stays `null` deliberately.** Art. 8(2) and 8(3)
  set per-metal minima for cobalt, lead, lithium and nickel, and the measurement
  basis differs between them — cobalt, lithium and nickel are measured "in active
  materials", lead as the share "present in the battery". One number cannot carry
  four metals over two denominators, and a reader would take it for a compliance
  figure.

- **`dpp-vc`'s JSON-LD context reads its prefix IRIs from `dpp-vocab` instead of
  hardcoding them**, and `dpp-vc` now depends on that crate. `dpp-vocab` was
  carved because the external-vocabulary-provenance mechanism existed twice at
  two standards of rigour — `dpp-aas` provenanced and CI-gated, `dpp-vc` inlining
  `gs1:` and `dpp:` with neither. `dpp-aas` migrated; this side did not, so the
  register had a consumer and a hold-out.

  The provenance was not absent, it was filed in the wrong place: a doc comment
  recorded the date GS1's definition was read, what it said and under what
  licence. That is the right content somewhere nothing can query it, nothing
  fails when the underlying record changes, and no `checkedOn` date is legible to
  the build.

### Fixed

- **`dpp-registry`'s divergence notice described two gaps that had been closed.**
  Its module doc listed three divergences from IR (EU) 2026/1778 — no commodity
  code, no registration-granularity or identifier-linking concept, and a
  bearer-token authentication assumption — and told readers *"do not treat these
  as an implementation target"*. The first two were reconciled in 0.16.0. The
  notice was not updated, so a published crate spent a release telling consumers
  not to build against types that had since been fixed.

  `docs/regulatory/COMPLIANCE.md` had the correct account the whole time, split
  between what the OJ text settles and what is still blocked on an unpublished
  API specification. The module doc was the stale copy.

  Rewritten to state the one divergence that remains — authentication is
  eIDAS-based (Arts. 4–5), not a bearer-token exchange, and that is structural —
  and to point at the doc for the rest rather than summarising it again. The
  count is deliberately gone: a summary count is the part that goes stale
  without anything failing.

- **`co2e/golden_vectors.rs` no longer implies an external oracle.** Its inputs
  are invented and its expected outputs come from the same formula the module
  implements, so agreement between them shows the arithmetic has not changed and
  nothing more. Its two siblings are honest about this — one states plainly that
  its vectors are not EU 2023/1669 conformance vectors, the other's constants
  trace to primary text — and this file had neither the provenance nor the
  disclaimer, leaving a reader to assume whichever they expected. The header now
  says what the vectors are and what would make them conformance vectors.
- **`dpp-vocab`'s README no longer asserts a claim its own record retracts.** It
  stated that the EN 18216 series "carries no OJEU citation, so there is no
  presumption of conformity to claim" — while shipping, in the same crate and the
  same release, a `jtc24` record whose `finding` calls that claim stale and cites
  the Implementing Decision that made it so. Both went to crates.io together.

  The paragraph's *conclusion* was right and survives: nothing in this crate
  licenses the phrase "JTC 24 conformant". Its *reason* was inverted, and the
  direction matters. A presumption that **is** available and that we cannot claim
  is a gap worth costing; one that does not exist is merely a fact about the
  world. The README now points at the record instead of summarising it.

- **`docs/regulatory/COMPLIANCE.md` listed the JTC 24 series as "Draft
  (monitoring)"**, the same stale claim in a second file. Corrected, with a note
  directing readers to the record rather than restating its finding again.

- **`schema_conformity.rs` no longer claims to be a conformity check.** Its
  header said it "approximates what a conformity assessment body would check";
  its field lists are our own expectations, asserted against a schema also
  written here. Both sides are ours, so agreement between them is evidence of
  internal consistency and nothing else — worth having as a regression test, but
  a different claim.

  The `JTC24_*` constants are renamed to `EXPECTED_*`: the old names implied a
  provenance they never had, since no EN clause text has been read. The header
  now records the unlock condition, which is a purchase rather than an
  engineering task — buy the standard, read it, replace the lists with
  clause-cited ones.


- **Zeroization covers the decrypted private key completely.** `decrypt_record`
  cleared the plaintext `Vec` but not the `[u8; 32]` copied out of it, and the
  length-check error path returned before clearing either. Both are now
  `Zeroizing`.

- **`SealPort` implementations must refuse a profile they do not advertise**, and
  `GhostSeal` no longer breaks that rule. It echoed whichever `sig_format` it was
  handed while advertising JAdES only, so asking it for CAdES produced a "CAdES"
  envelope from an adapter claiming not to support one. Harmless in itself —
  nothing a ghost returns is a real seal — but it made the ghost useless for
  catching that mistake in a consumer, which is most of what a ghost is for.

  `SealCapabilities::can_produce` defines the check once so adapters cannot
  disagree with their own advertisement, and it covers **both** axes: a provider
  producing the right envelope under the wrong certificate holder has not
  produced what was asked for, because the mode decides whose attestation the
  seal is. The ghost now advertises every format it will synthesise, which is all
  of the enumerated ones, and refuses anything else.

- **`SealMode::ProviderSeal` cited IR 2026/1778 Art. 19(4)/(5) for a claim those
  articles do not make.** Verified against the OJ text: Art. 19(4) permits a
  third party to perform *"registration actions in the registry"* on a verified
  operator's behalf, following the Art. 5 verification process — delegated
  **registration**, saying nothing about who may hold or use a qualified seal.
  Art. 19(5) is likewise about data: the operator *"shall be responsible for the
  data it submits to the Commission as manager of the registry and shall be
  considered as the controller of the data it submits"*.

  The doc comment additionally quoted 19(5) as *"shall remain fully responsible
  for compliance with the obligations set out in this Regulation"*, which is not
  its text. Both are corrected, and the mode's doc now states plainly that
  delegated registration is settled while delegated sealing is not.

- **`sector-battery` no longer reports a mean recycled-content percentage.**
  The plugin averaged whichever of cobalt, lithium, nickel and lead were
  declared and emitted the result as the flat `recycledContentPct` metric.
  Art. 8(2) and 8(3) set a **separate minimum per metal**, over two different
  measurement bases — for cobalt, lithium and nickel the share is measured "in
  active materials"; for lead it is the share "present in the battery". A mean
  conflates four thresholds and two denominators into one figure the regulation
  never asks for, and a reader takes it for a compliance number.

  `PassthroughBatteryStrategy` already declined to compute this figure, for
  these reasons, in a doc comment on the type. The two Apache-2.0 paths
  therefore disagreed about the same field — and because the plugin path wins
  wherever a battery plugin is loaded, the considered answer was the one that
  never ran. The metric is now unset on both paths; the four per-metal values
  continue to travel under `extra.recycledContentByMetal`, where they keep their
  own thresholds.

- **`just build-plugin` no longer writes outside this repository.** It compiled
  a plugin and then copied the artifact into a hard-coded directory in a sibling
  checkout, naming it. Building is this repo's business; installing the result
  wherever a host loads plugins from is that host's. The recipe now builds and
  prints the artifact path.

  It also now fails when the expected artifact is missing rather than assuming
  the build produced one. The sector plugins share a single Cargo workspace, so
  cargo writes to `plugins/target` — never to `plugins/sector-<name>/target`,
  which earlier layouts populated and which stale copies still sit in. Anything
  globbing the per-crate path for `*.wasm` finds a months-old binary and
  succeeds.

## [0.17.0] - 2026-08-13
- **A vocabulary record no longer carries a filesystem path into a non-public
  repository.** `ec-battery-guidance.json`'s `source` field recorded where a
  local copy of the Commission guidance document is filed. That file is
  `include_str!`d into `dpp-vocab`, so the path was compiled into the artefact
  published as 0.17.0 and is on crates.io permanently — this release stops
  carrying it forward, it cannot withdraw it. The citable provenance is
  unchanged and complete: the Commission download URL, the document title,
  version 1.0, 28 July 2026, the issuing directorate, the electronic-signature
  date and the CC BY 4.0 confirmation all remain. The named individual contact
  is also gone; the directorate identifies the source adequately and a personal
  name compiled into a published crate is a different distribution from a name
  on a public web page.

### Added

- **`just check-refs` — a gate step that reads prose.** Scans every text file
  for references to non-public sibling repositories, internal decision records,
  and the company internal planning material once described as a pilot. Runs
  first in `just check` and as its own CI job.

  Existing gate steps read Rust. Every recorded instance of this leak has been
  in prose or data — a module doc, a schema `description`, a README paragraph,
  and now a JSON `source` string — so a check that reads code was never going
  to catch one. The scanner is deliberately narrow: unambiguous patterns only,
  because a tripwire that cries wolf is a tripwire people switch off. It is
  pinned by a negative control — it fails on the record as 0.17.0 shipped it
  and passes on the corrected one.

### Breaking

- **`ElectronicsData.product_category` is a closed `DeviceType`, not a
  `String`.** Regulation (EU) 2023/1670 Art. 1(1) enumerates exactly four
  device types — smartphones, mobile phones other than smartphones, cordless
  phones and slate tablets. `laptop`, `monitor`, `tv`, `server`, `router`,
  `charger`, `earphone`, `pcb` and `other` carried no regulatory basis under
  any EU instrument, in force or dated, and are gone from the type, the schema
  enum and the sector manifest's `productCategories`.

  `DeviceType` carries no `#[serde(other)]` catch-all, same reasoning as
  `BatteryType`: a category outside the regulation's scope is not a value this
  sector can hold. New schema `v1.2.0`; a `v1.1.0 → v1.2.0` lens passes a
  surviving category through unchanged and **refuses** a removed one rather
  than substituting a value that would misdescribe the product. A stored
  record naming a removed category therefore does not deserialize directly —
  `Passport::from_stored` routes it through that lens and surfaces the
  refusal.

- **An unsold-goods passport must now declare an in-scope `commodity_code`, and
  its `productCategory` must agree with it.** 0.16.0 validated neither. A
  passport for `Sector::UnsoldGoods` now fails validation unless it carries a
  `commodity_code` inside one of ESPR Annex VII's two headings — apparel and
  clothing accessories (CN `4203`, `61`, `62`, `6504`, `6505`), or footwear
  (CN `6401`–`6405`) — and unless its `sectorData.productCategory` names the
  same heading. `home-textile` and `other` correspond to no Annex VII heading
  at all, so they contradict any in-scope code. Passports accepted by 0.16.0
  may be refused by this release.

  Two fields describing the same product must not contradict each other: the
  destruction ban applies by commodity code, and a passport whose own category
  word disagrees with the code is claiming a scope it has not demonstrated.

  `dpp_rules::unsold_goods::annex_vii::is_within_annex_vii_scope` keeps its
  boolean shape and is unchanged; `annex_vii_heading` is added alongside it for
  callers needing to know *which* heading matched.

- **`dpp-aas::OWN_NAMESPACE` is no longer public.** It moved to `dpp-vocab` and
  is reachable as `dpp_vocab::OWN_NAMESPACE`, with `dpp_vocab::is_own` as the
  namespace test — `dpp-aas` now defers to both rather than defining its own.
  Two definitions of where our namespace ends is the condition under which a
  gate and the thing it guards drift apart. Downstream code naming the constant
  directly must change its import.

- **A battery passport must now carry its unique identifier, model
  identification, place of manufacture and date of manufacture to publish.**
  The Commission's data-point guidance marks all four mandatory for every
  category it covers (points 1, 7, 8 and 9), but the requirements table omitted
  every one of them, so the publish gate let a passport through carrying none —
  no identifier, and no record of where or when the battery was made. They are
  now `Mandatory` for EV, LMT and industrial alike, which means a draft that
  published before this release will be refused until the four are supplied.

  Points 3 and 4 (manufacturer name and postal address) are *not* added here:
  they live on the passport envelope, where `Passport::validate` already
  requires them non-empty. The module's docs now say which guidance rows this
  table deliberately does not carry, so its length can no longer be mistaken
  for a claim of completeness against all 71.

- **`round_trip_efficiency_pct` and `internal_resistance_mohm` are back, marked
  legacy.** Both were deleted when Annex XIII points 1(n) and 1(o) split into
  pairs. Neither should have been: they were *mislabelled*, not harmful, and a
  stored record is entitled to keep its value under the name it was written
  with.

  Keeping them also lets the `v2.5.0 → v2.6.0` lens stop refusing.
  `internalResistanceMohm` cannot say whether it held the cell or the pack
  figure, so any lens that picked one would invent the distinction the split
  exists to record — and any lens that dropped it would lose the number. Now
  both legacy keys are carried verbatim and the successor fields carry new
  declarations only.

  This sets the standing rule, recorded on `BatteryData`: **a superseded field
  is marked legacy and retained; a field is deleted only when keeping it is
  itself the defect.** `BatteryType::Other` had to go because it silently
  discarded unrecognised categories; the withdrawn IDTA and ECLASS identifiers
  had to go because they asserted another organisation's authority falsely. An
  obsolete-but-honest field costs a doc comment.

- **Disclosure is now sourced from the passport's own schema version, and
  `ProductGroupAccessPolicy::from_catalog` is deprecated.** `for_schema_version` reads
  a field's access class from the schema the passport was validated against, so
  a published passport stays filtered by the classes that produced its frozen
  signatures — permanently, and with no new passport field. `from_catalog` is
  retained rather than removed: it still answers "what does the current build
  consider public", which is a fair question for tooling that is not serving a
  specific passport.

  **A field the declared version does not classify is now stripped from the AAS
  projection, for every audience.** Version-sourced disclosure is safer than the
  catalog map in every respect but one: an undeclared key is classified by
  nobody and would fall to the policy default. Raising that default does not
  work — the policy applies to the whole document, and the passport envelope's
  public fields are declared in no sector schema, so they would all vanish. The
  guard is therefore structural and scoped to `sectorData`, mirroring the
  existing unknown-sector backstop one level down. Reaching it needs an invalid
  passport, since every schema sets `additionalProperties: false`; this is
  defence in depth.

  Test fixtures take their schema version from the catalog rather than a
  literal. Three declared an old version while carrying data built from current
  structs — invalid the whole time, and invisible while the disclosure map
  ignored versions entirely.

- **A battery passport missing content its category makes mandatory can no
  longer be published.** `Passport::transition_to(Published)` now refuses the
  **first** publish when a field the Battery Regulation requires of that
  category is absent, reporting every missing field at once with the category
  named. A refused publish leaves nothing behind — no retention lock, no
  `published_at` — since retention lock is permanent and setting it on a failed
  attempt would make the passport unrepairable.

  The gate lives in `dpp-domain`, not in a consumer, so no caller can opt out of
  it: a check bolted onto one engine is bypassed by the next.

  **Only the first publish is gated.** `Suspended → Published` is not, because
  gating a republish would let a later change to the requirements table strand a
  passport that was lawfully published under the earlier one — and a
  retention-locked document cannot be repaired. Content is judged once, when it
  is fixed.

  **Portable and SLI batteries are ungated, deliberately.** The source covers
  electric-vehicle, LMT and industrial batteries only, and inventing a
  requirement it declines to state would be the defect this crate exists to
  avoid. That is a real hole, held open until a source covering those categories
  exists.

- **`SectorData::Battery` and `SectorData::Textile` now hold a `Box`.** Both
  product groups have real models rather than stubs, and an unboxed variant made
  *every* `SectorData` — a toy's included — as large as the largest one:
  `BatteryData` alone reached 1 KiB once the Annex XIII point 1 tier landed.
  Boxing keeps the enum the size of its largest *unboxed* variant and costs one
  indirection on those two paths only. Serde treats `Box<T>` as `T`, so **the
  wire is unchanged**; only Rust construction and destructuring move. The rule
  is the payload's size, not the sector — a stub that grows a body gets boxed
  when it does.

- **Annex XIII points 1(n) and 1(o) each become two fields, and one of them
  named the wrong thing.** Both are single fields in `v2.5.0` where the
  regulation asks for a pair.

  Point 1(n) requires round trip energy efficiency **when new** and **at 50 % of
  cycle-life**. `round_trip_efficiency_pct` was documented "at 50% state of
  charge" — a condition that appears nowhere in the annex, which has no
  state-of-charge qualifier at all. It becomes
  `initial_round_trip_efficiency_pct` and
  `round_trip_efficiency_at_half_cycle_life_pct`, so the condition travels with
  the field instead of in a comment that was wrong.

  Point 1(o) is *"internal battery cell **and** pack resistance"*.
  `internal_resistance_mohm` held one of the two without saying which, and
  carried the same invented "at 50% SoC" qualifier. It becomes
  `internal_cell_resistance_mohm` and `internal_pack_resistance_mohm`. The
  *measured* per-battery resistance is a different data point (point 4(a)) and
  keeps its single-value shape inside `dynamic_performance`.

  The `v2.5.0 → v2.6.0` lens carries the efficiency value across under its new
  name — the stored number was always the 1(n) figure whatever the comment
  said — and **refuses** a record carrying `internalResistanceMohm`, because
  one value cannot say whether it was cell or pack and choosing for it would
  invent the distinction the split exists to record.

- **`BatteryData.expected_lifetime_cycles` is now `Option<u32>`, and battery
  schema `v2.6.0` drops it from `required`.** Annex XIII point 1(j) does not
  reach every battery: the Commission's own data-point guidance marks it
  mandatory for EV and LMT but *"only applicable for some industrial batteries
  where lifetime can be expressed in cycles"*, and point 4(a) repeats the
  carve-out as *"except for non-cycle applications"*. A required field made an
  industrial battery with no meaningful cycle figure unrepresentable. The
  constraint belongs in a category-conditional rule, not in the schema.

  `BatteryData` is not `#[non_exhaustive]`, so **every** struct literal
  constructing it must be updated. Across this release the type goes from 37
  fields to 68 — the Annex XIII point 1, 2, 3 and 4 tiers, plus the four Annex
  VI Part A identity fields — and none of the 37 is removed. Struct-update
  syntax (`..base`) is unaffected; exhaustive literals are not. The
  `v2.5.0 → v2.6.0` lens is an identity: a relaxation plus optional additions
  cannot strand a record that already validated, which is why this hop passes
  through where the `v2.4.0` one refuses.

- **`BatteryData.battery_type` is required and closed.** Annex VI Part A
  point 2, made public by Annex XIII point 1(a), lists the battery category as
  mandatory content of the passport's publicly accessible tier — the field was
  `Option<BatteryType>` and `BatteryType` carried a `#[serde(other)]` catch-all
  that silently flattened any unrecognised value to `Other`, discarding it on
  round-trip. Art. 1(3) is a closed enumeration of five categories with a
  strictest-requirements tie-break that only functions over a closed set, so
  the catch-all is gone: an unrecognised value is now a parse error, the same
  fix already shipped for `CarbonFootprintClass`.

  New schema `v2.5.0`: `batteryType` moves into `required` and its enum drops
  `null`. A `v2.4.0 → v2.5.0` lens passes existing records through unchanged
  when `batteryType` is present and **refuses** — rather than inventing a
  value — when it is absent, since a passport published before the mandate
  cannot be made to satisfy it.

- **`Passport.product_category` is gone**, along with the `ProductCategory`
  type. It was a typed cross-sector sub-classification that measurement found
  had zero readers anywhere in this repo or the engine — `ProductCategory::`
  was never constructed outside tests. Every sector that needs sub-classifying
  already carries its own field for it, under its own name, sourced from its
  own regulation (e.g. battery's `battery_type`), and nothing bridged the
  envelope field to any of them. Deleting it removes a second, unvalidated,
  drifting model of the same information rather than losing any.

- **The JSON-LD passport context no longer borrows `schema:`.** `createdAt` and
  `updatedAt` now map to `dpp:createdAt` and `dpp:updatedAt` instead of
  `schema:dateCreated` and `schema:dateModified`, and the `schema:` prefix
  declaration is gone. Schema.org is `tracked` in `dpp-vocab` — evaluated and
  not adopted — so naming its terms was an unsupported claim, the same defect
  class `dpp-aas` was already gated against. A consumer of the `ld+json` door
  that resolved these two terms against Schema.org's vocabulary will see `dpp:`
  terms instead.

  **`gtin` is unchanged from 0.16.0** and still maps to `gs1:gtin`. It was
  withdrawn to `dpp:gtin` mid-cycle alongside the other two and restored before
  release once GS1's own definition had been read: verbatim at
  `https://ref.gs1.org/voc/gtin`, the 14-digit key with `skos:exactMatch` to
  `schema:gtin14` and `closeMatch` to the shorter forms, which is `Gtin`'s shape
  exactly, under Apache-2.0. The prefix now sits behind the same provenance gate
  as every `semanticId`, and `dpp-tests` fails the build if it stops being
  verified. Recorded because the two terms next to it did change, not because
  any consumer could observe this one moving.

### Added

- **`just semver` — the public API against the last published release.** All
  members publish in lockstep, so each release republishes every crate whether
  its API moved or not, which is the condition under which 0.13.0's removal of
  public constants went out unnoticed. The recipe lists every removal since the
  last release so it can be reconciled against this file's `### Breaking`
  section; that is now step 3 of the pre-release checklist, which previously
  named the tool but carried no command. Its first run found the
  `OWN_NAMESPACE` removal above, which had been recorded as an addition.

  It passes `--release-type patch` deliberately. Below 1.0 a minor bump already
  admits breaking changes, so the default question — *does the version admit
  it?* — is always answered yes: measured at 0.16.0 → 0.17.0, plain
  `cargo semver-checks` runs **0 of 253 lints** and reports "no semver update
  required". Not wired into `just check` or `just ci`: pre-1.0 releases are
  allowed to break, so it is red for most of any cycle and belongs to the
  release rather than the commit.

- **Disclosure classes now live in the schema version, via `x-disclosure`.**
  `ProductGroupAccessPolicy::from_schema` reads a field's access class from the schema
  it was validated against, instead of from the catalog's single unversioned map.

  The map is the problem it solves. A passport's signatures are frozen at
  publish, but the bytes each covers are produced at *serve* time by whichever
  policy is in force then — and the catalog carries one disclosure map against
  many schema versions. The day a delegated act reclassifies a field, the view
  served for an already-published passport gains one its frozen signature never
  covered, and verification fails in a way indistinguishable from tampering. A
  schema version is already stored on the passport and already authoritative for
  reads, so sourcing disclosure from there keeps every passport filtered by the
  classes that produced its own signature, permanently, with no new field.

  The annotation sits on the property rather than in a sidecar so a field cannot
  be added without its class appearing in the same diff, and
  `every_property_declares_a_disclosure_class` turns that into a build-time
  guarantee. The catalog map offers no such thing: a field added without an
  entry silently defaults to public, which for Annex XIII point 2, 3 or 4
  content is a leak rather than an omission.

  `from_catalog` is untouched and still in use; both are covered by a test that
  they agree, so the cutover can be its own change. An unparseable schema yields
  no policy rather than an all-public one.

- **`dpp-rules::batteries::passport_content` — which data points a category
  actually owes.** The schema declares almost every Annex XIII field optional,
  and that is not laxity: the obligations are per category. A field mandatory
  for an EV battery is *"not to be filled/displayed"* for an LMT one, and
  requiring it in JSON Schema would make a lawful industrial battery
  unrepresentable. The constraint lives here instead, as a function of the
  category.

  `annex_xiii_requirement(field, battery_type)` answers `Mandatory`,
  `Conditional`, `NotApplicable` or `Unknown` over a table with one row per data
  point and one column per category — deliberately the same shape as the
  Commission's own guidance table, so the two can be diffed rather than
  reconciled. Fields uniform across all three categories are listed explicitly
  rather than defaulted, because "checked, and uniform" and "not checked" must
  not look alike.

  Two distinctions the table exists to hold. `NotApplicable` is a recorded
  exclusion and `Unknown` is an absence of evidence — the guidance covers EV,
  LMT and industrial only, so portable and SLI answer `Unknown` rather than
  being silently exempted. And `fields_not_applicable` asks the complement of
  the usual question: a passport carrying a capacity threshold for exhaustion on
  an LMT battery is not missing anything, it is carrying content the guidance
  says does not belong, which no mandatory-fields check would ever notice.

- **Annex XIII points 2 and 3 — the non-public tiers.** `componentPartNumbers`
  and `sparePartsContacts` (point 2(b)), `safetyMeasures` (2(d)) and
  `testReportResults` (point 3). The first three are `restricted`; the last is
  `conformity`. Points 2(a) and 2(c) were already modelled — the
  cathode/anode/electrolyte composition and the dismantling instructions — so
  this closes points 2 and 3.

  A test now pins the *shape* of the lattice rather than one tier of it: point 2
  reaches **both** non-public audiences, point 3 reaches authorities **only**,
  and point 4 reaches a legitimate interest **only, and explicitly not
  authorities**. No integer ordering expresses that, which is why `Audience` is
  not `Ord`. It reads the shipped catalog, so a field added without its
  disclosure entry fails the build instead of leaking.

- **Annex VI Part A and Annex XIII point 1 — 20 fields, the public tier.**
  Hazardous substances other than Hg/Cd/Pb and the usable extinguishing agent
  (Annex VI Part A points 8 and 9); renewable content, minimal and maximum
  voltage, original power capability and power limits, the expected-lifetime
  reference test, the capacity threshold for exhaustion, the not-in-use
  temperature range and its reference test, the commercial warranty period, the
  cycle-life C-rate, Art. 13(4) marking information, the Art. 13(5) symbol, the
  EU declaration of conformity, and waste-battery information (Annex XIII
  point 1(f) through 1(s)).

  Three shapes decided rather than defaulted. `TemperatureRange` is one type
  because the annex asks for a range in three places, so a range cannot be
  half-declared. The warranty is a **duration in months**, not a date range:
  point 1 describes a model, and a warranty's start is a property of a sale.
  `HazardSymbol` is closed to cadmium and lead, because Art. 13(5) names exactly
  those two.

  `HazardousSubstance` is deliberately **not** `SvhcSubstance`, which textile,
  electronics and furniture already share. That type is REACH-shaped — a
  concentration against the Art. 33 threshold, an ECHA SCIP reference — and
  Annex VI Part A point 8 is a different instrument naming a different set.
  Sharing the struct would assert the concepts are the same.

  A test serialises a fully populated `BatteryData` against the current schema.
  `v2.6.0` sets `additionalProperties: false`, so a struct field added without
  its schema property now fails in CI rather than on a real passport — which is
  the drift a hand-written 20-field batch invites.

  Neither points 2 and 3 nor the document-shaped items of point 1 are projected
  to AAS: that submodel is a technical-data snapshot, and a reference to a
  document is not a property of the asset.

- **The Annex XIII point 4 individual-battery tier — battery schema `v2.6.0`.**
  Points 1 to 3 describe a battery *model*; point 4 describes one *physical
  battery*, and until now only its state-of-health half was modelled. Three
  additions complete it, each carrying the `individual` disclosure class, so
  they are withheld from the public **and from authorities** and released only
  to a holder of a legitimate interest:

  - `dynamicPerformance` (point 4(a)) — measured capacity, power, internal
    resistance, round-trip efficiency, their fade rates, and expected lifetime
    in both cycles and calendar years.
  - `batteryStatus` (point 4(c)) — a closed enumeration, because the annex
    spells the set out inline: original, repurposed, re-used, remanufactured,
    waste. No `#[serde(other)]`, for the reason already recorded for
    `BatteryType`.
  - `usageHistory` (point 4(d)) — charge/discharge cycles, negative events, and
    periodic environmental and state-of-charge readings.

  Boxed and kept separate rather than flattened onto `BatteryData`, because the
  same quantity is deliberately carried twice — declared per model and measured
  per battery. The Commission's guidance makes the pairing explicit, recording
  the dynamic capacity as *"same as data point number 11 (capacity), but now
  dynamic"*. Flattening would put the two readings side by side under
  near-identical names and let a filer put a measured value in a declared field.

  All 71 data points were read from the Commission's guidance document
  (v1.0, 28 July 2026) against the model. That reading also confirmed the
  existing `StateOfHealth` sum type is right: state of certified energy is
  mandatory for EV batteries and *"not to be filled"* for the other two, while
  the five-parameter list is the exact inverse — so an EV battery carrying an
  ohmic resistance is a document that must not exist, and the type makes it
  unrepresentable.

- **`Validator::optional_positive_int` in `dpp-plugin-sdk`.** For a field whose
  presence is conditional but whose value, once given, is still constrained.
  `optional_non_negative` would have admitted `0` and a fractional count.

- **`dpp-aas`'s semanticId provenance gate and `dpp-vc`'s JSON-LD context now
  share one gate: `dpp-vocab`.** `dpp-aas/src/semantic_ids/allowlist.json` is
  deleted — its `tracked` records move to `dpp-vocab` as two new authority
  records, `idta` and `eclass`, each freshly re-verified against the
  authorities' own current publications rather than restated from the removed
  file. `OWN_NAMESPACE` is no longer defined twice — see **Breaking** above for
  the import change that follows. A new test in `dpp-tests` walks the JSON-LD
  context's
  declared prefixes the same way the AAS gate walks `semanticId`s, so both
  wire surfaces are covered by the one rule.

- **`dpp-vocab` — a register of the upstream vocabularies this project may name,
  and the gate that refuses the ones nobody has read.**

  Naming another organisation's term asserts, to a machine, that our field means
  what that organisation says its identifier means. Until now that claim had two
  homes at two standards of rigour: `dpp-aas` recorded per-identifier provenance
  and gated it in CI, while the JSON-LD context inlined `gs1:` and `schema:`
  prefixes and three term mappings with no record at all.

  The rule is one line: **an identifier is either in the `urn:odal-node:`
  namespace, or it belongs to a vocabulary somebody has read.** There is
  deliberately no third category. Six of the fourteen are `verified` — each
  because a person read the authority's own publication, not because the claim
  looked plausible — and every other third-party identifier is refused. That is
  the accurate state of what this project knows, not a placeholder.

  Fourteen records ship in `vocabularies/`, one JSON file per authority, each
  carrying the finding that got it to its status and the step that would move it
  on. Two of them record something worth stating plainly: the IRIs under which a
  third-party site serves the European Commission's battery-passport guidance
  and GEFEG's BatteryPass-Ready attributes are **that site's own coinages** —
  the Commission publishes none — so those records carry a null namespace and
  the gate refuses anything under the intermediary's prefix.

  Tests keep the six IDTA and ECLASS identifiers removed in 0.13.0 permanently
  refused, and assert that `http://` and `https://` forms of a namespace are
  different namespaces, since several EU persistent identifiers are minted on
  `http` and an IRI is compared as a string.

  A leaf crate: no workspace dependencies. Everything else here changes when an
  EU regulation changes; this changes when GS1 or IDTA publishes, which is why
  it sits apart from the passport model rather than inside it.

### Changed

- **The battery AAS submodel projects 17 fields it previously dropped.** What an
  AAS consumer receives for a battery changes accordingly. Added: the four Annex
  VI Part A identity fields, the two carbon-footprint ruleset provenance fields,
  `usableExtinguishingAgent`, `hazardSymbol`, `hazardousSubstances`, the two
  reference-test conditions, `commercialWarrantyPeriodMonths`,
  `recycledContentReportingYear`, `placedOnMarketDate`, and the three
  temperature ranges (each a collection of `minC`/`maxC`, since the two numbers
  mean nothing apart).

  `carbonFootprintClass` is the one that was actively wrong rather than merely
  absent: the mapper emitted the bare label while the type's own doc comment
  says it is "meaningless without the two provenance fields — the same label
  denotes different thresholds under different revisions of the scale". An
  exported class with no ruleset is not a weaker claim than a qualified one, it
  is an unfalsifiable one. The class and its ruleset now travel together.

  Ten schema properties still do not project, and the mapper now says why for
  each: seven are documents, contacts or time series that a technical-data
  snapshot deliberately excludes; `expectedLifetime` and `stateOfHealth` are a
  recorded gap rather than a decision.

- **`carbonFootprintClass` and `dueDiligenceUrl` are barred from a battery
  passport for now.** The Commission's guidance marks both *"not to be
  filled/displayed as of February 2027 — format still to be specified in the
  upcoming implementing act"*, and the per-category table had no row for either.
  Both are now `NotApplicable` for every covered category, the same class
  `ratedCapacityAh` already carried for the same words. Advisory rather than
  blocking: the publish gate reads only the mandatory set, so a passport
  carrying one is flagged, not refused.

  Not to be confused with disclosure. `dueDiligenceUrl` is Annex XIII point 1(d)
  and therefore *public* once it is filled; whether a field may be seen and
  whether it may be filled are different axes, and this release changes both in
  opposite directions for the same field.

- **All 71 guidance data points are now accounted for.** The per-category table
  previously stated that the difference between its length and the guidance's 71
  rows was unclassified. Each row has since been walked against the model and the
  module records where every one went: envelope fields, one-row-per-block
  groupings for the point 4 tiers, rows the guidance defers, and rows restated
  elsewhere in the annex. Four omissions found and closed — see the Breaking
  entry on the identity data points.

### Fixed

- **Battery schema `v2.6.0` now declares four Annex VI Part A fields the type
  had emitted since v2.0.0 with no schema version admitting them.** Because the
  battery schema sets `additionalProperties: false`, a passport that populated
  `manufacturingDate`, `manufacturingPlace`, `batteryModelId` or
  `batteryPassportNumber` failed validation outright — a battery could not
  record when or where it was made. All four are public: Annex XIII point 1(a)
  makes the whole of Annex VI Part A publicly accessible, and the four map to
  Part A point 4 (date of manufacture, month and year), point 3 (place of
  manufacture), the battery-identifying half of point 2, and the Art. 77(3)
  unique identifier respectively.

  Folded into `v2.6.0` rather than added as a new version. `v2.6.0` is itself
  unreleased — 0.16.0 shipped battery schemas up to `v2.4.0` — so there is no
  published artefact to preserve and no lens to write. A new version would have
  recorded a migration between two states that never both existed in the world.

  Verified against the OJ text of Reg. (EU) 2023/1542, which also corrects the
  record on two points: `batteryPassportNumber` is governed by Art. 77(3),
  which requires conformance with the ISO/IEC 15459 series, not by a pending
  implementing act; and Part A point 4 asks for month and year, so
  `manufacturingDate`'s `DateTime<Utc>` carries more precision than the
  regulation requires and none beyond month/year should be relied on.

- **`criticalRawMaterials` and `dueDiligenceUrl` are public, not restricted.**
  Annex XIII point 1(b) lists "critical raw materials present in the battery"
  in the same sentence as chemistry and hazardous substances — both of which
  were already public — and Annex VI Part A point 10 reaches the same result
  through point 1(a). Point 1(d) puts responsible-sourcing information in the
  publicly accessible tier likewise. Classified `restricted`, both were being
  withheld from the public view the regulation requires them to appear in.
  Corrected in `v2.6.0` for the same reason as above: nothing has been
  published under it, so the reclassification costs nothing. After a passport
  exists, it would not be free — a disclosure class is frozen into that
  passport's signatures.

- **The fully-populated battery fixture is now exhaustive and
  compiler-enforced.** It previously ended in `..sample_battery_data()`, which
  fills the remainder with `None`; serde skips `None`, so those fields never
  reached the schema and the drift above stayed invisible for seven schema
  versions while a test named "every field the Rust type can emit" passed.
  The literal now lists every field with no base expression, so adding one to
  `BatteryData` fails to compile until it is populated here — the only
  completeness check available without runtime reflection. It also resolves the
  version from the catalog instead of naming one, so it cannot quietly end up
  asserting against a superseded schema.

  The same guard now exists for textile, the other product group with a real
  model rather than a stub. A mechanical struct-versus-schema sweep across all
  ten sectors found battery the only one that had drifted; the other nine were
  at exact parity.

- **A misspelt `x-disclosure` class published the field it was meant to
  withhold.** `ProductGroupAccessPolicy::from_schema` matches four known tokens and
  drops anything else, so `"restrcted"` produced no map entry and the field fell
  through to the `Public` default. One transposed character was enough, and the
  coverage tests could not catch it because they asserted only that *some*
  string was present.

  Both coverage tests now validate the token against the four the constructor
  accepts, so a typo fails the build rather than the audience check. Raising the
  default instead does not work: the policy applies to the whole document, and
  the passport envelope's public fields are declared in no sector schema, so a
  non-public default would erase them.

## [0.16.0] - 2026-08-07

### Added

- **A CI job loads every Environment through an external AAS implementation.**
  `aas-core3.0` 1.1.4 (aas-core-works, Python), pinned exactly, in its own
  workflow so the main gate never acquires a Python dependency and
  `cargo build --workspace` keeps needing no infrastructure.

  It deserialises, runs the specification's own constraint verification, and
  round-trips. That is the only check here that can catch a member no schema
  sees — IDTA sets `additionalProperties` nowhere in 3.0, 3.1 or 3.2 — which is
  how `kind` and `unit` both shipped.

  **It covers metamodel 3.0 only**, while the schema gate covers 3.0, 3.1 and
  3.2. The pin, that scope, and the reason a lenient implementation is useless
  as an oracle are recorded in `dpp-tests/fixtures/aas/NOTICE.md`.

  Passing it is not IDTA conformance. Public wording is "passes aas-core3.0
  1.1.4 for metamodel 3.0", never "IDTA-conformant".

- **`Passport::from_stored` reads a document as it was actually stored,
  instead of assuming it already matches the current struct shape.** A
  document written under an older `schemaVersion` used to be handed straight
  to `serde_json::from_value`, so any non-additive change to a persisted
  sector-data shape — a newly required field, a renamed key — made every
  older document unreadable the moment a reader upgraded, with no signal
  before the 500.

  `from_stored` tries the direct, current-shape read first — most schema
  evolution is additive, and the common case pays nothing extra. Only on
  failure does it fall back to upcasting `sectorData` through the registered
  lens chain (`schemas::lens`) and retrying.

  That fallback upcasts as far toward the current version as the registered
  lenses reach, rather than demanding a chain that lands on it exactly. The
  distinction is not academic: a sector whose schema has moved on additively
  since its last lens has no hop ending at the current version, so an
  exact-path search would refuse every document the lenses it *does* have
  would have made readable. Battery is already in that position. The
  remaining additive gap needs no transform by definition, so the deserialize
  closes it.

  Two distinct, typed failure shapes, never a panic or a bare
  `serde_json::Error`: `DppError::SchemaIncompatible` when the recorded
  version is older than current and no lens bridges any of the gap — not
  always fixable by writing one, since a required field the document
  predates has no honest transform and this crate will not synthesize one —
  and `DppError::Serialisation` for a shape mismatch unrelated to a
  bridgeable version gap.

  **Envelope fields (everything on `Passport` outside `sectorData`) are
  deliberately not covered.** A lens transforms one sector's sub-object; an
  envelope field is shared by every sector's stored documents, so bridging a
  non-additive envelope change would need a transform over the whole
  document, where one mistake corrupts every sector at once instead of one.
  The envelope's rule is stricter instead: additive only, permanently, no
  exception path.

- **`LensRegistry::upcast_toward`** upcasts as far toward a target version as
  the registered lenses reach, returning the version actually reached.
  `upcast` is unchanged and still demands an exact path — right for a caller
  asking to see one specific version, wrong for a reader that only needs
  stored data readable at the current one.

- **`SectorData::model_identifier`** — which field of a product group's data is
  the *model* identifier, so a registration can link it as Art. 8(4) and 8(5)
  require. Only the battery group carries one today (Annex XIII §1); the match
  is exhaustive rather than wildcarded, so adding a product group that has one
  is a compile error rather than a silent "no model design exists" told to a
  registry. `RegistrationRequest::from_published_passport` now populates
  `model_id` from it.
- **`CommodityCode`** — customs tariff classification (HS-6, CN-8, TARIC-10),
  validated structurally. Separators are refused rather than stripped:
  compacting `"8507 60 00"` would turn a mistyped code into a different, valid
  tariff heading.
- **`Granularity` and `RegistrationLevel`** — the model / batch / item level a
  registration declares and the higher-level identifiers Art. 8(4) and 8(5)
  require it to link. Absence is lawful; a claimed-but-blank identifier, or one
  finer than the declared level, is refused.
- **`TransferNotification::validate`** — the type previously had no validation
  at all. Both operators must be identified and a reason given. The two
  signatures are deliberately *not* required: a transfer is countersigned only
  on acceptance, so requiring one would make a pending transfer unnotifiable.
- **`TransferReason::wire_str`** — a stable wire form, spelled out rather than
  derived from `Serialize`, so renaming a variant cannot silently change what a
  registry receives.
- **`ResponsibleOperator::eu_operator_id_scheme`** — pairs a scheme with the
  EU-assigned identifier, so a value is never stated without saying what it is.

### Breaking

- **`AasProperty` loses `unit` and `description`; neither was a member of
  `Property`.** Found by running the committed Environments through
  aas-core-works' `aas-core3.0` reference implementation, which **rejected all
  eleven** — `DeserializationException: Unexpected property: unit`.

  `unit` belongs to `DataSpecificationIec61360`, reached through
  `embeddedDataSpecifications`; `description` belongs to `Referable` and is a
  non-empty array of `LangStringTextType`, not the `Option<String>` this carried.
  With both removed, all eleven load, pass the spec's own constraint
  verification with zero violations, and round-trip byte-identically.

  The two failed differently, and the difference is the useful part. A **wrong
  type on a real member** (`description`) is caught by the JSON Schema gate — it
  was latent, not silent, and would have failed the moment anything populated it.
  An **unknown member name** (`unit`, and `kind` before it) is caught by no
  schema at all, because none of 3.0/3.1/3.2 sets `additionalProperties`. Only a
  strict loader refuses it.

  *Migration:* the units are unstated rather than lost — the field names carry
  them (`co2ePerUnitKg`, `nominalVoltageV`, `expectedLifetimeYears`). Restoring
  them properly needs an embedded `DataSpecificationIec61360`, which references
  IDTA's data-specification template IRI and therefore needs a verified
  provenance record, not a self-certified constant. The four `*_property`
  helpers drop their trailing `unit` argument.

- **`PassportCredential` and `DppAccessCredential` no longer reference
  `schema.odal-node.io`, which has no DNS record.** Both hard-coded a second
  `@context` entry pointing at a `/credentials/...` path on that host — a
  string entry in `@context` is fetched by a conforming processor at
  expansion time, so a dead one fails the whole document, and a lenient
  processor drops every term it cannot define. Neither type went through the
  `dpp_vc::jsonld::REMOTE_CONTEXTS` seam that a prior release added for
  exactly this reason, which is how each independently grew its own dead
  entry.

  Both now inline their term map instead, following that same precedent:
  `context` becomes `Vec<serde_json::Value>` (was `Vec<String>`) so the
  second entry can be an object rather than a URL. A cross-crate test now
  enumerates every `@context` array the workspace can emit — not just the
  passport envelope — against one verified-resolvable list, so a third type
  cannot repeat this unnoticed.

  *Migration:* callers building either credential type unchanged still get a
  valid, resolvable `@context`. Anyone matching the second `@context` entry
  as a specific string must instead match on the inline term map object.

- **`SectorDescriptor` gains a required `retentionYearsBasis` field, marking
  whether `retentionYears` is sourced from an adopted legal text or carried as
  an assumption.** `retentionYears: 10` shipped identically for every sector,
  but checked against the OJ texts it is sourced for three (toy, detergent,
  construction — each regulation states 10 years after placing on the
  market), a documentation-retention figure for a different obligation for
  battery (Reg. (EU) 2023/1542's 10-year figures are technical documentation
  and conformity records, not passport availability, which sits with the
  unadopted Art. 77(9) act), and unsourced for the rest: ESPR Art. 9(2)(i)
  ties retention to a product group's expected lifetime, delegated per group,
  and no ESPR product-group delegated act has been adopted.

  A plausible number with no traceable basis is the same defect class the
  claim-provenance work exists to prevent. Rather than silently changing the
  figures — which nobody can currently source better — the new
  `RetentionBasis` marker makes the distinction explicit on every manifest,
  with the citation or caveat in that sector's `notes`.

  *Migration:* any manifest or `SectorDescriptor` literal must add
  `retentionYearsBasis` / `retention_years_basis`; there is no default.

- **`RegistrySyncPort::notify_transfer` takes the whole transfer record and the
  registry's record id**, replacing `(PassportId, String)`.

  The old signature could not express a transfer. A notification names *both*
  legal persons on either side of a handover and carries the two JWS signatures
  by which they authorised it; the port handed an adapter only the incoming
  operator's identifier, so the outgoing operator could only be sent as empty
  strings and both signatures were discarded. It also carried no way to say
  *which* registry record the handover amends.

  *Migration:* pass the `TransferRecord` and the registry id returned when the
  passport was registered. A caller that does not yet hold one must wait rather
  than send an unattached notification.

- **`RegistrationRequest` gains `request_id`, `operator_name`,
  `operator_identifier_scheme`, `granularity`, `model_id`, `commodity_code` and
  `backup_url`**, and `from_published_passport` takes a `RegisteringOperator`
  and a `RegistrationGranularity`.

  `RegistrationPayload::validate` requires a non-empty operator legal name, and
  nothing carried one — so no registration this crate could build passed its own
  validation. The operator's name, country and identifier scheme are facts about
  the operator rather than the product, so they come from the caller; the
  passport records the *manufacturer*, which is frequently a different legal
  person.

  *Migration:* build the request with `RegisteringOperator { legal_name,
  country, identifier_scheme }` sourced from operator configuration. `request_id`
  is minted once and must be replayed unchanged on retries — it is the
  idempotency key, and a fresh one per attempt makes a retry look like a new
  registration.

- **`RegistrationPayload` gains `level`, `commodity_code` and `backup_url`, and
  `item_id` becomes `Option<ProductItemIdentifier>`.**

  Registration happens at model, batch or item level (IR (EU) 2026/1778
  Art. 8(1)); an unconditional item identifier asserted item granularity for
  every product group regardless of what its delegated act requires.

  *Migration:* set `level` to the level the applicable delegated act specifies.
  `item_id` is required at item level and refused above it.

- **`OperatorIdentifier::validate` now refuses an empty `scheme`.**

  The per-scheme check accepts any unrecognised scheme, including the empty one,
  so an identifier with no scheme previously validated and was submitted as
  though well-formed. *Migration:* state the scheme (`vat`, `lei`, `eori`,
  `duns`, `did`, …).

- **`RegistryStatus::Transferred` removed; `RegistryStatus::Deactivated`
  added.**

  `Transferred` had no counterpart in `RegistryStatusCode` and was unreachable —
  a transfer amends a record, it does not restatus it. `Deactivated` was
  previously collapsed into `Rejected`, which are opposite situations: a
  rejection is a defective submission that can be corrected, a deactivation is a
  record withdrawn from service.

- **`Passport` gains `commodity_code`.** Additive for construction via struct
  update syntax; breaking for exhaustive struct literals.

- **`RegistryEndpoint` URLs changed.** The previous hosts were invented and
  resolve to nothing; production and test now use the Commission's published
  addresses. Paths beneath them remain unspecified.

### Changed

- `docs/regulatory/COMPLIANCE.md` now separates what the OJ text fixes (and has
  been reconciled) from what only the published API specification can fix. Its
  previous claims that the commodity code was "absent from the passport model
  entirely" and that the payload "models no granularity concept at all" were
  true when written and are no longer.

### Fixed

- **The member gate now walks every class, not just the shell.** It was added
  with `kind` and scoped to `AssetAdministrationShell`; `unit` was sitting one
  level down on `Property` the whole time. It now checks every object that
  declares a `modelType` against that class's own member set, derived from the
  intersection of all three vendored revisions, and refuses a `modelType` no
  revision defines. A gate scoped to where the last defect was found is scoped
  to the wrong place.

- **Two unit tests asserted the defect.** `property_with_unit_serialises`
  checked `json["unit"] == "kg"`, so the suite agreed with the code rather than
  with the metamodel and the bug passed CI for as long as it existed. Replaced
  by `a_property_carries_no_unit_member`, which asserts the absence and then
  checks the members that *are* part of the class still ship, so it cannot pass
  by emitting nothing.

## [0.15.0] - 2026-08-04

### Added

- **Every AAS Environment is validated against IDTA's published JSON Schemas
  for metamodel 3.0, 3.1 and 3.2, and must satisfy all three.** The schemas are
  vendored under `dpp-tests/fixtures/aas/`, each with its tag, commit date,
  retrieval date, size, hash and licence recorded alongside it, and every
  sector's Environment — plus the generic fallback and a deliberately sparse
  passport — is checked against every one of them.

  Until now nothing checked this crate's output against anything but its own
  expectations, and the output was invalid in four separate ways (below). An
  external oracle is the only kind of test that could have caught that.

  **All three rather than the newest, because no revision is uniformly the
  strictest.** The `idShort` name rule moved in both directions: 3.1 relaxed
  3.0's `^[a-zA-Z][a-zA-Z0-9_]*$` to permit interior hyphens, and tightened it
  to require two or more characters. So `state-of-health-pct` is legal under 3.1
  and 3.2 but not 3.0, while a one-character `a` is legal under 3.0 but not 3.1
  or 3.2 — and validating against any single revision leaves the others' rule
  unenforced.

  That is not academic here: `idShort` is the one constraint whose satisfaction
  depends on a passport's *contents* rather than on our code, because the
  generic sector mapper builds names from operator-supplied JSON keys. Targeting
  the intersection is what "loadable by an integrator's toolchain, whichever
  revision it implements" actually requires. The divergence is asserted by a
  test rather than only described, so a future revision that converges the rules
  reports itself. Reasoning and update procedure: `dpp-tests/fixtures/aas/NOTICE.md`.

  **Schema-valid is not IDTA-conformant.** This establishes metamodel validity
  and nothing else — not conformance, which needs IDTA's own test engine, and
  not submodel-template conformance, which needs the templates.

  It also has one blind spot worth naming, because it caught us: **none** of the
  three revisions sets `additionalProperties` anywhere, so a member that is not
  part of a class validates in silence in all of them. Upgrading revisions would
  not have helped. That is a separate gate — see the `kind` defect below.

- **One AAS `Environment` per product group is committed** under
  `dpp-tests/fixtures/aas/environments/`, regenerated with
  `UPDATE_AAS_FIXTURES=1 cargo test -p dpp-tests`.

  A mapper change now arrives as a reviewable JSON diff rather than a green test
  run; the files are an artefact a partner can open in their own AAS tooling;
  and they let a human read what we actually emit, which is how four metamodel
  defects survived several releases. They are themselves validated against the
  vendored schema and checked field-by-field against each sector's disclosure
  map, so the bytes a reviewer reads are bytes the gate has also inspected.

### Fixed

- **An unrecognised sector's fields no longer reach the AAS projection.**
  `build_aas_from_passport` resolves its disclosure policy from the catalog and
  falls back to the passport-level defaults when the sector has no entry. Both
  policies classify unlisted fields as `Public` — which is safe only because a
  *listed* sector's non-public fields are listed. An unlisted sector has nothing
  listed, so every field it carried was unlisted, therefore `Public`, therefore
  emitted. The less this build knew about a sector, the more of it was published.

  Such a sector is now reduced to its discriminant before any mapper sees it,
  **for every audience** — an unmodelled sector has no field policy for any of
  them, so a credentialed reader must not receive more of it than an anonymous
  one. The sector remains identified: `ProductIdentification` carries the tag.

  This closes a gap between the library and its callers rather than a live leak.
  Both of the platform's public doors already applied this backstop, and its AAS
  door additionally rejects any passport without a GTIN, which an unmodelled
  sector never has. The exposure was to third parties: this is public API of a
  published crate, and a consumer calling it directly — as AASX packaging will —
  got everything.

  *Behaviour change:* the AAS output for an unmodelled sector no longer carries
  its fields. Anything depending on them was depending on the leak.

### Breaking

- **`SubmodelTemplate::is_placeholder` is a method, derived from the
  identifier, not a stored field.** It answers "does this template still name
  our own concept rather than a ratified third-party one", which is decided
  entirely by whether the semanticId sits under `urn:odal-node:` — now exported
  as `semantic_ids::OWN_NAMESPACE`, so the provenance gate and this rule cannot
  disagree about where our namespace ends.

  It was a hand-maintained `bool`, and it had already gone wrong. When battery's
  identifier was reverted out of the Catena-X namespace into ours on 2026-07-29,
  the flag stayed `false` and `version` stayed `"6.0.0"` — the Catena-X aspect
  model's version, against an identifier ending `:1.0`. The single template
  exempted from the conformance gate was exempt on the strength of an identifier
  it no longer carried. Battery's `version` is corrected to `"1.0"`, and a test
  now asserts every declared version matches the version its identifier ends
  with.

  **Every sector template is a placeholder today**, and a test states that as an
  explicit inventory rather than a loop over the derived flag — which would
  agree with itself whatever the data said. Adopting a real third-party
  identifier is now a visible diff in that list.

  *Migration:* read `t.is_placeholder()` instead of `t.is_placeholder`.

- **The AAS projection now emits a valid AAS document.** Five defects, four of
  which produced output no AAS parser would accept:

  - `AssetInformation` omitted `assetKind`, the class's **only** required
    member. It is now `"Instance"` — a passport describes a manufactured item,
    never a type definition.
  - `AssetAdministrationShell.submodels` held bare `{"id": …}` objects. The
    metamodel types them as `Reference`; they are now `ModelReference`s with a
    single `Submodel` key. `AasSubmodelRef` is replaced by `AasSemId::submodel`.
  - The `AasSubmodelElement::Reference` variant serialised
    `modelType: "Reference"`. `Reference` is not a submodel element at all — it
    is the pointer type carried *inside* one. The variant is now
    `ReferenceElement`, and `AasReference::value` is an `AasSemId` rather than a
    bare `String`, since that is how the metamodel types it. Build one with
    `AasReference::external`.
  - Empty arrays reached the wire. `conceptDescriptions`, `submodelElements`,
    `SubmodelElementCollection.value` and `submodels` are all `minItems: 1`, so
    `[]` is invalid where an absent member is fine. All four are now omitted
    when empty — which is exactly what masking produces whenever a sector's
    public tier is thin, so this was reachable in normal operation, not only in
    edge cases.

  The fifth is the one the schema could not see: `AssetAdministrationShell`
  carried a `kind` member. `kind` reaches a class through `HasKind`, which
  `Submodel` composes and the shell does not — so it was never a member of that
  class, and `AasShell::kind` is gone. It validated for as long as it existed,
  because IDTA sets `additionalProperties` nowhere in the schema: a member that
  is not part of a class passes in silence. A strict AAS loader is what rejects
  it, and the loader is what decides whether a partner can open our output.

  A gate now checks the shell's members against the class's own member set,
  derived from the vendored schema by following its `allOf`/`$ref` inheritance
  chain rather than restated as a list here. It is written over the whole member
  set rather than as "`kind` is absent", because the next one will not be called
  `kind`.

  *Migration:* consumers matching on `AasSubmodelElement::Reference` rename the
  arm to `ReferenceElement` and read the target from `value.keys`; consumers
  reading `shell.submodels[..].id` read `keys[0].value` instead; consumers
  reading `shell.kind` drop it — the value was always `"Instance"` and was never
  a member of the class. Nothing that consumed the previous output was consuming
  valid AAS, so there is no correct-before/incorrect-after case to migrate.

## [0.14.1] - 2026-07-31

### Added

- **`AasEnvironment` and `build_aas_environment`** — the self-contained AAS
  document form, carrying shells and submodels in one payload. This is the
  *file* shape rather than the API shape: an AAS server serves shells and
  submodels from separate endpoints, while an Environment is what you return
  when a caller wants the whole twin in one response, and what an AASX package
  contains.

  It belongs here rather than in a consumer because there must be exactly one
  serialisation of it. An HTTP door and an AASX package that each assembled
  their own envelope would drift, and the drift would stay invisible until a
  partner's tooling disagreed with ours. The builder delegates to
  `build_aas_from_passport`, so the passport is masked for its audience before
  any mapper runs and there is no envelope-shaped route around the disclosure
  seam — asserted by a test that a `restricted` battery field is absent from a
  public Environment and present for a legitimate-interest caller.

  **No conformance is claimed.** The field names follow the IDTA JSON
  serialisation, but nothing here has been checked against the published schema
  or a reference implementation; that is separate, deliberate work.

## [0.14.0] - 2026-07-31

### Breaking

- **Key handling carries its own algorithm.** Signing and verification read the
  algorithm from the key record instead of a global constant. `KeyEntry` gains
  an `algorithm` field and is now `#[non_exhaustive]`; `PublicKeyInfo` carries
  the algorithm alongside `verifying_key_hex`. `dpp-vc`'s `did:web` builder no
  longer hardcodes `kty: "OKP"` — the JWK shape comes from
  `KeyAlgorithm::public_key_jwk`, which also makes a **mixed-curve key history**
  representable, so an operator who ever rotates across curves gets a DID
  document with both kinds of archived key.

  Verification now binds `alg` to `KeyRecord::algorithm`. A JWS header can only
  ever *confirm* what the key already says; it can no longer select the
  verification path. A header disagreeing with the key record is rejected.

  `is_allowed_alg` still returns true for exactly one algorithm — **no second
  curve is added here.** This is the shape only, landed while it is still cheap
  to break the API; adding a curve later is additive rather than breaking, which
  is the whole point of doing it in this order.

  *Migration:* `KeyEntry` is `#[non_exhaustive]`, so downstream struct-literal
  construction no longer compiles — build it through the keystore. Anything
  reading `PublicKeyInfo` positionally must account for the new field.

- **Port traits dispatch on the catalog key, not the `Sector` enum.**
  `ComplianceStrategy::sector() -> Sector` becomes `sector_key() -> &str`;
  `ComplianceRegistry::compute` and both `PluginHost` methods take `&str` in
  place of `Sector`/`&Sector`.

  Taking the enum meant a plugin could only be loaded for a sector this build
  already had a variant for — the opposite of what 0.13.0's open sector axis is
  for. Plugin manifests are string-keyed and the catalog is the source of
  sector identity.

  **`SectorData` is unaffected** and still appears in these signatures: it is
  the payload, not the dispatch key, and it has been key-preserving since
  0.13.0.

  *Migration:* call `Sector::catalog_key()` at the call site. Implementors
  rename `sector()` to `sector_key()` and return a `&str`.

- **Typed AAS mappers now exist only for sectors whose acts are in force.**
  Seven hand-written mappers are removed — `aluminium`, `construction`,
  `detergent`, `furniture`, `steel`, `toy`, `tyre`. Each named an AAS submodel
  template that no standards body has ratified, which is a claim about a third
  party's data model that we could not support. They render through the generic
  sector projection instead.

  **Kept:** `battery`, `electronics` and `unsold_goods` — the three sectors the
  catalog marks `in_force` — plus `textile`, which is carried deliberately as a
  single recorded exception rather than by rule.

  The CI gate in `dpp-tests/tests/all_sectors_aas.rs` **inverts**: it used to
  require a typed, non-generic submodel for every catalog sector; it now asserts
  that only in-force sectors and the named carve-out carry one, so a provisional
  sector gaining a typed mapper fails the build.

  *Migration:* consumers of the seven removed groups receive the generic
  submodel shape. No `SectorData` variant was removed — the schema stays either
  way, so deleting the Rust struct would relocate the guess rather than retire
  it.

- **`build_aas_from_passport` masks the passport before any mapper sees it.**
  The signature gains an `audience` parameter and returns
  `Result<_, AasError>`. Filtering runs at the entry point through the same
  `filter_by_audience` seam the public view uses — not afterwards, and never
  inside the mappers. **There is deliberately no unmasked entry point.**

  This closes a real exposure: the mappers previously emitted every field they
  knew of, including **eight of battery's ten non-public fields** — among them
  `stateOfHealthPct`, the individual-tier field that was served publicly in
  0.10.0. The projection is not reachable over HTTP today, so nothing leaked
  through this path; the fix lands before the door opens.

  A post-hoc filter over the assembled AAS tree would not have worked: it
  matches on `idShort`, and a mapper that misspells one (as `battery.rs` did)
  produces a field the filter cannot recognise as restricted.

  *Migration:* pass the caller's `Audience`. `AasError::Masking` is returned if
  the filtered document no longer deserialises into a `Passport` — that is a
  disclosure-policy defect (a required field classified non-public), not a
  caller error.

### Added

- **`dpp_domain::VERSION`** — the `dpp-core` version a consumer was compiled
  against. A downstream crate cannot discover this on its own, since
  `CARGO_PKG_VERSION` resolves to the calling crate. Platforms embedding this
  library record it alongside their own version so a compliance determination
  can be traced to the code that computed it. All core crates share one version
  under lockstep, so `dpp-domain`'s is the workspace's.

- **Every schema for a sector not in force carries a draft marker** stating that
  validating against it is not evidence of compliance. A provisional sector's
  schema is our reading of an instrument nobody has ratified, and a reader of
  the file alone could not previously tell. A **bidirectional CI gate** ties the
  marker to the catalog status, so promoting a sector is a deliberate two-part
  edit — `dpp-tests/tests/provisional_schema_marker.rs`.

### Changed

- **Crate descriptions and keywords corrected.** The 0.13.0 reshuffle moved the
  `did:web` builder and the credential stack out of `dpp-crypto` without moving
  its metadata, so it advertised a capability it no longer had and pointed
  crates.io searches for `did-web` at the wrong crate. `dpp-aas` kept an `idta`
  keyword that its description had deliberately dropped, and `dpp-domain` did
  not mention the per-field disclosure policy it gained. This metadata is
  **immutable once a version is published**, so it can only be corrected in a
  new release.

### Fixed

- **Untyped sectors validate against their embedded schema** instead of being
  rejected outright unless the caller supplied a validator. The crate already
  embeds schemas for these sectors; without this, removing a typed lane would
  have turned into a hard regression for anyone sending that sector's data.

## [0.13.0] - 2026-07-30

### Breaking

- **The sector axis is open on the wire.** `Sector` and `SectorData` were plain
  derives — `SectorData` internally tagged on `sector` — so a passport whose
  sector was not one of the twelve variants **failed to deserialize**, and
  `SectorData::Other` matched only the literal tag `"other"`, discarding the
  real key. The catalog, the schema registry, the per-field disclosure map and
  the plugin manifests were all string-keyed data; the wire was the one closed
  part, so adding a product group meant releasing this crate.

  `Sector::Other` now carries the wire tag (`Other(String)`), `SectorData::Other`
  carries both tag and payload (`Other { sector, data }`), and both types have
  hand-written `Serialize`/`Deserialize` that fall through to those variants
  instead of failing. An unknown sector round-trips **byte-identically** — the
  test compares serialised bytes rather than `Value`s, since a signature is
  computed over bytes and `Value` equality would not catch a renormalisation.

  Adding a product group is now a catalog manifest plus a schema file.

  *Migration:* `Sector::Other` → `Sector::Other(key)`; construct untyped payloads
  with `SectorData::other(value)` — which reads the tag from the object and
  returns `Option`, see below — and match them as
  `SectorData::Other { sector, data }`. `Sector::catalog_key` and
  `wire_str` return `&str` rather than `&'static str`, and `Sector` is no longer
  `Copy`. `validate_sector_data_with_registry` now looks up a validator by the
  sector's **own key** rather than by a literal `"other"`.

  Deliberately **not** included: the ADR's companion change deleting typed lanes
  for provisional sectors. Eight of eleven catalog sectors are provisional —
  including textile, which is the pilot — so that is a capability decision, and
  unlike the wire format it is not clamped to first issuance.

- **`dpp-digital-link` is reduced to GS1; AAS moves to the new `dpp-aas`.**
  The crate had come to carry four unrelated capabilities — GS1 Digital Link
  parsing, AAS mapping, JSON-LD and link-type negotiation — three of which were
  not in its name. The AAS module was 56% of the crate and had no consumer at
  all, so every dependent that wanted a GS1 parser compiled an AAS mapper to
  get one.

  The crate **keeps its name**: what remains is GS1 Digital Link parsing and
  GS1 link-type negotiation, which is what the name says.

  *Migration:* `dpp_digital_link::{DigitalLink, validate_gtin, short_serial,
  build_qr_url, Gs1LinkType, DppMediaType, ResolutionRequest, negotiate, …}`
  are unchanged and stay put. `dpp_digital_link::aas::*` moves to `dpp_aas::*`.
  `dpp_digital_link::jsonld::*` moves to `dpp_vc::jsonld::*`. No types,
  signatures or serialised output changed — only the crate a symbol lives in.

- **`dpp-crypto` is reduced to cryptographic primitives; Verifiable
  Credentials, `did:web` and status lists move to the new `dpp-vc`.** Signing
  bytes is a different job from deciding whose signature means what, and the
  two have different audit surfaces and rates of change. `dpp-crypto` keeps
  `jws/` and `keystore/`; `dpp-vc` takes `credential/`, `status_list`,
  `did_builder`, `passport_credential` and `local_service`.

  `LocalIdentityService` moves too, and not by preference: it depends on both
  `jws`/`keystore` and `did_builder`/`passport_credential`, so leaving it
  behind would have made `dpp-crypto` depend on `dpp-vc` and closed a cycle.
  The dependency direction is `dpp-vc → dpp-crypto → dpp-domain`.

  *Migration:* `dpp_crypto::{AllowAllIssuers, CredentialBuilder, CredentialRole,
  CredentialStatus, DppAccessCredential, DppCredentialSubject, RevocationOutcome,
  StaticTrustedIssuers, StatusList, TrustedIssuerRegistry, VerificationResult,
  check_revocation, verify_credential_*, LocalIdentityService, PassportCredential,
  PassportCredentialSubject}` → `dpp_vc::`. `dpp_crypto::identity::did_builder`
  → `dpp_vc::did_builder`.

- **The disclosure contract moves from `dpp-crypto` to `dpp-domain`.** Which
  fields a role may see describes what a passport *is* — the classes are
  declared as data in the sector manifests — so it belongs with the passport,
  not with the primitives that sign it. `dpp-crypto`'s re-exports are removed.

  A consequence worth stating: `access/` was the only module in `dpp-crypto`
  referencing `dpp_domain`, so **`dpp-crypto` now has no workspace dependencies
  at all.**

  *Migration:* `dpp_crypto::access::{ProductGroupAccessPolicy, filter_by_audience,
  PolicyDecision}` and the flat `dpp_crypto::{…}` re-exports of the same three
  → `dpp_domain::access::`.

- **Persisted value objects move out of `dpp-domain::ports` into
  `dpp-domain::domain`.** `ports/` held types the `Passport` aggregate imports
  back — `ComplianceResult` and `SealedEnvelope` and their field types — so the
  seam was not a seam. `ports/{compliance,seal}` now contain only traits.

  *Migration:* none required. Every moved type is re-exported from its former
  path, so existing imports continue to resolve. Prefer
  `dpp_domain::domain::{compliance,seal}` in new code.

### Changed

- `KeyStore::public_key` and `PublicKeyInfo` (with its fields) are now `pub`
  rather than `pub(crate)`. The `did:web` document builder lives in `dpp-vc`
  and needs exactly this — public key material and revocation state, never the
  private key.

- **Six third-party AAS `semanticId` values are replaced with `urn:odal-node:`
  identifiers.** The removed values claimed IDTA and ECLASS authority and were
  malformed rather than merely stale: four used an
  `admin-shell.io/IDTA/<document-number>/<v>/<v>` form that IDTA does not use
  (its identifiers are name-based, e.g.
  `https://admin-shell.io/idta/nameplate/3/0/Nameplate`); the ECLASS IRDI
  carried Code Space Identifier `01` — Classification Class — while being used
  as a Property semanticId, where `02` is the Property space; and
  `urn:idta:aas:submodel:digital-product-passport:1.0` was coined rather than
  looked up (IDTA's is `https://admin-shell.io/idta/cds/dppMetadata/1`).

  `urn:samm:io.catenax.battery.battery_pass:6.0.0#BatteryPass` was **also
  withdrawn**, on different grounds. The identifier is real, correctly formed,
  current, and CC-BY-4.0 with no membership gate — but whether the Catena-X
  aspect model describes the field set our `BatteryTechnicalData` submodel
  carries was never checked. A malformed identifier fails closed; a well-formed
  one naming the wrong concept fails **open**, because a consumer resolves it
  and maps our fields onto it confidently and wrongly. It becomes
  `urn:odal-node:aas:submodel-template:battery-technical-data:1.0`.

  **`dpp-aas` therefore emits no third-party semanticIds at all.** All seven
  tracked identifiers, with findings and the correct value where known, are
  recorded in `dpp-aas/src/semantic_ids/allowlist.json` under `tracked`; a test asserts
  none of them is permitted.

  Adopting the correct IDTA identifiers is deliberately **not** part of this
  change: it requires reading the specifications, and substituting one
  unverified identifier for another would repeat the defect. An honestly
  namespaced own identifier states that a concept is ours; a wrong IRDI states
  that it is IDTA's, to a machine.

  *Migration:* consumers matching on the previous constants must re-map. The
  affected submodels are `ProductIdentification`, `ManufacturerInformation`,
  `EnvironmentalImpact`, `MaterialComposition`, `Repairability` and the generic
  passport submodel.

- **Submodel and Property `semanticId`s are now distinct.** Four identifiers
  previously served as both the semanticId of a Submodel and of a Property
  inside it. `PRODUCT_NAME`, `MANUFACTURER_NAME`, `CO2E_PER_UNIT` and
  `REPAIRABILITY_SCORE` are new and carry the property role.

- **`SectorData::other` returns `Option<Self>`.** It previously took the tag
  verbatim, so `SectorData::other(payload_tagged_battery)` produced
  `Other { sector: "battery" }` — a second representation of a typed sector that
  does not compare equal to `Sector::Battery`, misses every typed match arm, and
  is refused by `validate_sector_data` even though the same bytes deserialize
  into a valid `Battery`. It now returns `None` for any tag this build types.

  *Migration:* handle the `Option`. Payloads with an unknown tag, or with no
  tag, are unaffected.

### Fixed

- **The JSON-LD context no longer references URLs that 404.** The context was
  defined twice — `dpp_vc::jsonld` referenced
  `https://ref.gs1.org/standards/digital-link/context/`, and `dpp-engine`'s
  resolver hand-rolled its own referencing `https://odal-node.io/schemas/dpp/v1`.
  **Both return 404.** A string entry in an `@context` array is fetched at
  expansion time, so a dead one fails a conforming processor outright and makes
  a lenient one drop every term it cannot define; with bare keys in the payload,
  the `ld+json` door conveyed no linked data at all.

  The vocabulary is now **inlined**. Hosting a context document is a commitment
  to keep a URL resolving for as long as any passport references it — years,
  under ESPR retention — and that is an operational obligation rather than a
  library decision. An inline term map cannot 404, and hosting one later does
  not invalidate passports issued now. `https://www.w3.org/ns/did/v1` is the
  only remote context retained, verified to resolve.

  `REMOTE_CONTEXTS` and `context_value()` are new: the second exists so the
  resolver consumes this definition instead of building a second one.

### Added

- **README examples are compiled in the gate.** Each publishable crate pulls its
  README in as a doctest, and `just check` runs `test-doc` — `cargo nextest`
  does not execute doctests, so these examples were previously never compiled.

### Fixed

- The battery AAS submodel emitted `dueDigiligenceUrl`; it now emits
  `dueDiligenceUrl`. A test had been asserting the misspelling.

### Added

- `dpp-aas/src/semantic_ids/allowlist.json`, plus a CI gate asserting that
  every emitted semanticId is either `urn:odal-node:*` or carries a provenance
  record naming who verified it against the authority's source and when. An
  entry missing `verifiedOn` or `verifiedBy` is refused. The previous mechanism
  was a comment, and a comment cannot fail a build.

## [0.12.0] - 2026-07-29

### Breaking

- **`Passport` gains `disclosure_signatures: BTreeMap<String, String>`.**
  Previously a passport carried only `jwsSignature` (the full payload) and
  `publicJwsSignature` (the public view), so a non-public reader —
  `LegitimateInterest` or `Authority` — received a body that neither proof
  covers: to anyone actually verifying it, that is indistinguishable from
  tampering. The new field carries one JWS per non-public disclosure set,
  keyed by `disclosure_key` (e.g. `public+restricted+individual`) rather than
  by audience name, since ESPR's ~14-class actor vocabulary is not battery
  Art. 77(2)'s three audiences and the delegated act mapping actors to data
  does not exist yet. *Migration:* `Passport` has no `Default` impl or
  builder, so this is breaking for every struct-literal construction site —
  add the field (empty `BTreeMap` for drafts).

### Changed

- **CI now runs the sector plugin test suite and builds all ten to Wasm.**
  0.11.0 added `just test-plugins` to the local gate but noted CI did not run
  it, and `wasm-build.yml` compiled only three of the ten plugins. Both gaps
  are closed: `ci.yml` runs `just test-plugins`, and `wasm-build.yml`'s build
  matrix now covers all ten.

### Documentation

- **Corrected the registry identifier citation.** The persistent identifiers
  were attributed to "ESPR Article 13" (which establishes the *registry*, not
  the identifiers) and miscounted as four. They are specified by **Annex
  III** — product (b), operator (g)/(h), facility (i) — three classes;
  `ProductItemIdentifier` is the product identifier at item granularity
  (Annex III point (b)), not a fourth class.

## [0.11.0] - 2026-07-25

### Breaking

- **`AccessTier` is replaced by `Audience` + `Disclosure`.** Reg. (EU) 2023/1542
  Art. 77(2) assigns three audiences to four Annex XIII data sets, and it is not
  an ordering: conformity test reports (point 3) go to authorities only, and
  individual-battery data (point 4) to legitimate-interest holders only, so
  neither audience contains the other. Any `>=` comparison necessarily either
  hands authorities data the regulation withholds or hides point-2 data from
  someone entitled to it. *Migration:* `filter_by_access_tier` →
  `filter_by_audience`; `ProductGroupAccessPolicy::{field_tiers, default_tier,
  tier_for_field}` → `{field_disclosure, default_disclosure,
  disclosure_for_field}`; `SectorDescriptor::access_tiers` → `disclosure`, and
  the manifest key `accessTiers` → `disclosure` with values `professional` →
  `restricted`, `confidential` → `conformity`; `CredentialRole::access_tier()` →
  `audience()`; `TrustedIssuerRegistry::is_trusted_for_tier` →
  `is_trusted_for_audience`; `Passport::redact` and `redact_sector_data` take an
  `Audience`. Consumers who acted on the 0.10.0 note to read `lintResult` at
  `AccessTier::Professional` should now read it as `Disclosure::Restricted`,
  visible to both `Audience::LegitimateInterest` and `Audience::Authority`.
- **Calculators select their ruleset by governing-law date.** `co2e::calculate`
  and `repairability::calculate` take an `AssessmentClock { law_in_force_on,
  computed_at }` instead of reading the wall clock, and `Ruleset` no longer
  offers a "is this active today" check. Staged EU obligations attach at a regulated
  triggering event, so a battery placed on the market in 2030 must not acquire
  the 18 Aug 2031 minimums by being audited in 2033. *Migration:* build a clock
  with `AssessmentClock::placed_on(date)` from the product's own record — there
  is deliberately no `now()`.
- **`EffectiveDateBound` is replaced by `Effectivity`**, which can state
  `Pending { empowerment, adoption_deadline }`. The `2100-01-01` sentinel is
  gone: it asserted a calendar date for an act that does not exist.
  `Ruleset::effective_dates()` → `effectivity()`.
- **`resolve_repairability` returns `Assessability<T>`** instead of `Option`,
  separating `NotYetInForce` / `Undetermined` / `Expired` / `OutOfScope`. None of
  those is non-compliance, and `Option` could not tell them apart.
- **`CalculationReceipt::new` / `for_ruleset` take an `AssessmentClock`** and the
  receipt gains `assessed_as_of`. Without it a receipt names the ruleset it cited
  but not whether that was the right one to cite.
- **`CarbonFootprintClass` is a validated newtype, not an `A`–`E` enum.**
  Art. 7(2) defines no class labels and requires the Commission to review the
  number of classes every three years; the previous `#[serde(other)]` variant
  silently flattened any unrecognised label to `Other`, losing it on round trip
  under a qualified seal. *Migration:* `CarbonFootprintClass::new(label)?`.
- **`annex_x_shortfalls_{2031,2036}` → `art8_shortfalls_{2031,2036}`.** Annex X
  is the due-diligence raw-materials list; the recycled-content shares are in
  Art. 8(2)/(3), which cross-reference Annex VIII.
- **`BatteryData` gains fields and boxes two.** New: `placed_on_market_date`,
  `carbon_footprint_class_ruleset_id` / `_version`,
  `recycled_content_reporting_year`, `state_of_health`, `expected_lifetime`. The
  two Annex VII measurement blocks are boxed — they are large, optional and
  rarely populated, and inline they pushed `SectorData` past clippy's
  `large_enum_variant` threshold.
- **`DppSectorPlugin::generate_passport` now takes `PluginInput` by value**
  instead of `&PluginInput`, so a pass-through implementation returns its
  input directly instead of cloning it. `meta()` and `capabilities()` now
  have default implementations built from two new required methods,
  `plugin_identity()` and `schema_version_range()` — a plugin supplies its
  identity fields and supported schema range once, instead of hand-assembling
  the full `PluginMeta`/`PluginCapabilities` structs. *Migration:* implement
  `plugin_identity()` and `schema_version_range()`; drop a hand-rolled
  `meta()`/`capabilities()` unless it genuinely needs non-default values.
- **`RulesetId`/`RulesetVersion` now wrap `&'static str`** instead of
  `String`, and no longer derive `Deserialize` — every concrete `Ruleset`
  impl in this crate constructs them from a compile-time literal, never from
  external input. *Migration:* replace `RulesetId("...".to_owned())` with
  `RulesetId("...")`; a caller that was deserializing a `RulesetId` from
  untrusted input was never a supported use and has no replacement.
- **Sector GTIN fields migrated from `String` to the validated `Gtin`
  newtype** across aluminium, construction, detergent, electronics,
  furniture, steel, textile, toy, and tyre sector data. *Migration:* build
  with `Gtin::parse(&s)?` instead of assigning a raw string; read with
  `.as_str()` or `Display` where a `&str`/`String` is needed.
- **Country-of-origin field unified across sectors.** Aluminium,
  construction, detergent, furniture, steel, textile, and toy sector data
  previously used sector-specific names (`countryOfManufacture`,
  `countryOfProduction`, `countryOfManufacturing`); all now use
  `countryOfOrigin` (`country_of_origin` in Rust). Each affected sector's
  JSON Schema gained a new minor version reflecting the renamed field.
  *Migration:* update field access and any stored/transmitted JSON using the
  old per-sector names.
- **`MaterialEntry::origin_country` renamed to `country_of_origin`** for
  consistency with the sector-level rename above.

### Added

- **Annex VII state of health and expected lifetime** (battery schema v2.2.0 and
  v2.4.0). Both parts are modelled as sum types because each is two disjoint
  lists, and the optionality follows the annex's own wording — items qualified
  "where possible" are `Option`, the rest are required. Part B deliberately
  excludes EV batteries: Part A names them, Part B does not. These supersede the
  existing scalar `state_of_health_pct` and `expected_lifetime_cycles`, which are
  retained (and still populated by older records) rather than removed.
- **The enacted EU 2023/1669 repairability index** (`repairability_index`),
  alongside the pre-existing non-regulatory heuristic in `repairability`. The
  two are separate modules because they are separate things: the heuristic is a
  six-parameter internal score, the index is the Annex II/IV scoring the
  delegated act actually prescribes for smartphones and slate tablets.
- **Art. 8(1) declaration duty** (`art8_declaration_duty_for`), separate from the
  Art. 8(2)/(3) minimums. Its date is conditional on an unadopted delegated act,
  so it answers `NotYetDue` below the floor (certain — the real date can only be
  the floor or later), `Undetermined` on or after it. Schema v2.3.0 adds
  `recycledContentReportingYear`: Art. 8(1) requires the shares per model, per
  year and per plant, so a bare percentage is not the declaration.
- **`docs/architecture/EFFECTIVE-DATES.md`** — the date model, and a
  specification for the deferred `max(floor, entry-into-force + N months)`
  arithmetic, including the rule that entry into force is read from the Official
  Journal and never inferred.
- **Art. 77(3) and Art. 78(d) conformance positions** in
  `docs/regulatory/CONFORMITY.md`, both marked with what is verified and what is
  not.
- **`just test-plugins`, wired into `just check`.** The sector plugins are
  excluded from the workspace, so the gate never ran their tests; it caught two
  real failures the first time it ran. Note that CI does not yet run this step:
  `wasm-build.yml` compiles each plugin to `wasm32-wasip1` but never runs its
  tests, and `ci.yml`'s `nextest --workspace` cannot reach them because the
  plugins are excluded from the workspace. Their test suites are therefore
  covered by `just check` locally only.
- **Drift guard on product categories** — a catalog category that is not a legal
  value of its schema enum now fails the build.
- A libFuzzer target round-tripping the plugin ABI envelope
  (`AbiResult`/`PluginCapabilities`) through encode/decode, catching panics
  on malformed Wasm-boundary input. CI-only; not part of `just check`.

### Changed

- **`dpp-registry::RegistryStatusCode` is now re-exported from the crate
  root** — previously reachable only via its full internal module path.
- Sector plugins (`plugins/sector-*`) consolidated into a shared Cargo
  workspace instead of 10 independently-versioned crates, and their
  duplicated codec-dispatch, country-code table, and `threshold_status`
  logic now live in `dpp-plugin-sdk`, shared instead of copy-pasted per
  plugin.
- `Passport::validate()` now returns structured, JSON-Pointer-addressed
  field errors (`ValidationErrors`) instead of a flat error list, and
  consolidates several previously-scattered validation helpers.
- Numerous internal-only dedup refactors with no public API change: shared
  test fixtures across `dpp-tests`/benches/`dpp-crypto`/`dpp-plugin-traits`,
  shared numeric-tolerance helpers in `dpp-rules`, shared receipt/threshold
  helpers in `dpp-calc`, and `dpp-crypto` keystore cleanup avoiding an
  unnecessary decrypt-for-pubkey round trip.

### Fixed

- **`lintResult` leaked into the public passport view.** `Passport::redact` and
  `ProductGroupAccessPolicy::passport_default()` each carried their own copy of the
  field classification and had drifted: the policy classified `lintResult` as
  restricted, `redact` never removed it. Both now read
  `PASSPORT_FIELD_DISCLOSURE`. This completes the 0.10.0 change that moved
  `lintResult` off the public view — only one of the two paths was fixed then.
- **The QR serial disclosed the passport's creation time.** `short_serial` cut
  the GS1 AI 21 serial from the first ten bytes of a UUIDv7 — a millisecond
  timestamp — so serials sorted in creation order and their first twelve hex
  characters decoded to the creation instant. Now derived from the random tail.
  **This changes the QR URL for a given passport;** the resolver is GTIN-keyed,
  so the serial is not a resolution key.
- **Three wrong legal citations**, verified against the Official Journal text:
  Annex X → Art. 8(2)/(3) for recycled content, Art. 10(6) → Art. 10(5) for the
  minimum-values empowerment, and `REGULATORY.md` had both recycled-content phase
  dates as 1 January rather than 18 August, excluded SLI from Phase 1, and placed
  LMT in Phase 1 instead of Phase 2.
- **`Regime::Other` was unreachable.** An externally-tagged `Other(String)`
  rendered as `{"other": "…"}` and an unrecognised value failed the whole
  deserialise, so a manifest naming a new instrument broke catalog loading.
- **State of health was served publicly.** `stateOfHealthPct` carried no
  disclosure classification, so it fell through to the public default; Annex XIII
  point 4(b) restricts individual-item data to persons with a legitimate
  interest. **This defect is present in the published 0.10.0 and every earlier
  release that had the field** — it is not new to this cycle. Any deployment
  serving a public battery view from 0.10.0 or earlier has been disclosing it.
- **Repairability index classified an unrounded value.** Annex IV point 5.4
  rounds to two decimals before classification against the Annex II Table 4
  boundaries.
- **Reg. (EU) 2025/1561 recorded** in the battery `legalBasis`, read from the OJ:
  it amends Art. 48 only, moving the due-diligence trigger to 18 Aug 2027 and the
  guidelines deadline to 26 Jul 2026. The widely-reported "reduced scope" is not
  in the instrument.
- Two stale architecture claims in `dpp-digital-link`'s and
  `dpp-plugin-traits`' docs corrected.

### Performance

- **`dpp-digital-link`'s JSON-LD passport context is now cached** instead of
  rebuilt on every call.
- `BatteryData`'s AAS submodel builder now calls `BatteryChemistry::wire_str()`
  directly instead of the generic JSON-round-trip `enum_wire_str()` helper.
- `Gtin`/`Gln` check-digit validation no longer heap-allocates a `Vec` per
  call — uses a fixed stack buffer instead.

## [0.10.0] - 2026-07-20

### Added

- **`dpp_rules::canonical::content_hash`** — the single canonical JCS
  (RFC 8785) content hasher, shared by ruleset-bundle verification and by
  downstream evidence consumers that previously re-implemented it. Fallible by
  design: RFC 8785 rejects non-finite floats, and a hasher fed untrusted input
  must be able to return an error rather than abort the process. Behind the
  `bundle` feature, which supplies the JCS and SHA-256 dependencies.

### Breaking

- **`lintResult` is no longer served at the `Public` access tier.**
  `ProductGroupAccessPolicy::passport_default()` now maps it to
  `AccessTier::Professional`. The lint result is deliberately re-computable
  after publish and every re-run restamps `assessedAt`, so serving it `Public`
  placed a guaranteed-to-change field inside the payload the public signature
  is computed over — a served body that stops verifying against its own proof
  for reasons that are not tampering. *Migration:* consumers that read
  `lintResult` from an unauthenticated public view must request the
  Professional tier; it is operator- and auditor-facing quality data, not
  consumer-facing content.

### Changed

- **`patch_fields` now rejects the lineage edges.** `parentPassportRef` and
  `componentRefs` joined `PROTECTED_PATCH_FIELDS`. Both are create-time by
  construction and sit inside the signed public view: a second-life passport is
  issued as a *new* record, and changing a published bill of materials is a new
  passport version (`supersedesId`), not an in-place edit.
- **`dpp_rules::bundle::verify::content_hash` now delegates** to
  `canonical::content_hash`, mapping its error into `RulesetError::Malformed`.
  Signature and behaviour are unchanged; a consumer outside the ruleset channel
  should call the canonical function directly rather than adopt `RulesetError`.

### Fixed

- **The `bundle` module was never compiled or tested by this workspace's own
  gate.** No crate enables `dpp-rules`' `bundle` feature, so `just check` and CI
  silently skipped the signed-ruleset format and its fail-closed verification
  entirely — two tests in it had been failing on `main` since before 0.9.0.
  `--all-features` is now passed to test, lint and doc in both the justfile and
  CI, and the two tests were repaired: their premise (that `serde_json` coerces
  an overflowing float literal to infinity) no longer holds, so they became
  tripwires on the upstream guarantee that keeps the hasher's error path
  unreachable.

### Documentation

- **`docs/architecture/PRODUCT-LINEAGE.md`** — design proposal for the
  bill-of-materials and second-life edges, recording the requirements pass the
  initial cut shipped without. Headline finding: Battery Regulation (EU)
  2023/1542 Art. 77 requires a second-life passport linked to "the battery
  passport **or passports** of the original battery **or batteries**", which
  `parent_passport_ref: Option<PassportRef>` cannot express. Not implemented;
  phases 2–3 are breaking and scheduled for a later minor.
- **EU registry status corrected, and its rules pinned to the OJ text.** The
  registry became operational on 20 July 2026 under Commission Implementing
  Regulation (EU) 2026/1778. `COMPLIANCE.md` now records, with article
  citations, who may register and on what credential (Arts. 4–5, 8(1)), that a
  third party may register on an authorised operator's behalf while the operator
  remains fully responsible (Art. 19(4)–(5)), the registry's structure
  (Art. 3), the granularity and identifier-linking rules (Art. 8(1), (3)–(5)),
  and the automated checks applied on submission (Art. 8(7)). The preparatory
  `dpp-registry` types are recorded as *known to diverge* from it: no commodity
  code (stored for customs "release for free circulation" per Art. 3(e) and
  validated where relevant per Art. 8(7)(d)), no granularity or
  identifier-linking concept, and a bearer-token auth assumption where the
  specification uses eIDAS verified-operator identity.
- **`SealPort` records what "qualified" requires**, verified against the OJ text
  of Regulation (EU) No 910/2014: a qualified electronic seal is the conjunction
  of an advanced seal (Art. 36), a qualified signature creation device
  (Art. 3(32)) and a qualified certificate (Art. 3(30), Annex III). An adapter
  producing an advanced seal over a qualified certificate does not satisfy it.
- **Transfer-of-responsibility article pin** in `COMPLIANCE.md`, reconciled
  against the operative text: no article establishes a transfer mechanism;
  Art. 11(1)(e) carries the continuity duty, while Art. 9(1)'s data-accuracy
  duty — cited elsewhere in the repo as part of the transfer basis — stands.

## [0.9.0] - 2026-07-17

### Added

- **`dpp-digital-link::short_serial`** — derives a GS1-conformant AI 21 serial
  from a passport UUID: the first 10 bytes encoded as lowercase hex, exactly
  20 characters, drawn only from `[0-9a-f]` (URL-safe and within the GS1
  encodable set). Non-sequential, so a public carrier leaks no production
  volume. This is the intended way to put a passport id on a physical carrier
  now that AI value lengths are enforced (see Breaking).
- **Typed errors for the new validation** (additive variants):
  `DigitalLinkError::ValueTooLong` (an AI value exceeds its GS1 length cap);
  `dpp-calc` kernel errors for a ruleset whose effective period has not started
  and for a computation that overflows to a non-finite value; catalog
  descriptor errors for a `current_schema_version` that is not valid semver or
  not listed in `schema_versions`.

### Breaking

- **GS1 AI value lengths are enforced at parse time.** `DigitalLink` parsing
  rejects an AI value exceeding its GS1 General Specifications cap with
  `DigitalLinkError::ValueTooLong { code, max_len, actual }` — notably a serial
  (AI 21) longer than 20 characters, which previous releases accepted. A raw
  36-character passport UUID can no longer be carried in AI 21. *Migration:*
  derive the carrier serial with the new `short_serial`, or supply your own
  GS1-conformant value. `build_qr_url` documents the same contract: GTIN
  (AI 01), optional batch/lot (AI 10), serial (AI 21) — values percent-encoded,
  serial GS1-conformant.

### Fixed

- **Non-finite values can no longer masquerade as results.** A plugin metric
  inserted directly into `PluginResult.metrics` (bypassing the `with_metric`
  guard) fails serialisation on `NaN`/`Infinity` instead of silently becoming
  JSON `null`, and the ABI envelope returns `AbiResult::Error` rather than a
  spurious success. `dpp-calc` refuses a computation that overflows to a
  non-finite value — a legally cited figure must never silently become
  Infinity.
- `dpp-calc` rejects a ruleset whose effective period has not started (e.g. a
  pending delegated act using the `2100-01-01` sentinel) instead of computing
  against it.
- Catalog descriptor validation: `current_schema_version` must be valid semver
  and appear in `schema_versions`.
- Input-validation and error-handling hardening across the keystore (migration
  and store), registry identifier parsing, passport validation functions,
  rules bundle verification, JSON-LD context handling, and the in-repo Wasm
  sector plugins.

### Documentation

- `docs/architecture/IDENTITY.md` §6 rewritten to the shipped carrier design:
  the QR encodes a GS1 Digital Link built from verified passport fields on the
  deployment's configured resolver base (replaces the description of a
  proprietary-path scheme with a `sig` hint that was never implemented).
- `README.md` proof-bound wording made precise (what is discarded vs. what is
  retained and served under tiered access) and the standards sentence corrected
  (six of the eight JTC 24 ENs published 27 May 2026; EN 18239/18246 pending).
- `docs/regulatory/CONFORMITY.md` standards currency updated.

## [0.8.0] - 2026-07-13

### Added

- **Cross-operator passport references (`PassportRef`).** A resolvable,
  hash-pinned reference to another operator's passport
  (`dpp-domain::domain::passport::PassportRef`: `{ uri, publicJwsHash }`).
  `dpp-domain::Passport` builds two edges on it — `parent_passport_ref`
  (second-life successor lineage) and `component_refs` (bill of materials).
- **BOM cycle-detection graph (`dpp-domain::domain::graph`).** A pure, bounded
  reachability check (`check_edge`) that refuses a component edge which would
  close a cycle or exceed the depth cap (`DEFAULT_DEPTH_CAP = 6`) over the local
  graph; cross-operator cycle safety stays a verify-time concern.
- **Read-time schema upcast lenses (`dpp-domain::schemas::lens`).** Pure,
  versioned `v_n → v_m` transforms so an old signed record stays byte-identical
  yet remains consumable by new-schema readers. `LensRegistry` composes
  multi-hop chains and refuses downcasts / missing hops with a typed error;
  ships the battery `1.0.0 → 2.0.0` lens (derives `ratedEnergyWh` from
  `ratedCapacityKwh`). Upcast only — the past can read the future never.
- **Lineage / BOM linkset relations.** `dpp-digital-link::Gs1LinkType` gains
  first-class `Predecessor` / `Successor` and `HasComponent` / `IsComponentOf`
  variants under Odal's own vocabulary namespace (GS1 defines no lineage or BOM
  relation).
- Property-based test harness (`proptest`) plus a `cargo-fuzz` scaffold for the
  GS1 Digital Link parser.

New **`dpp-rules::lint`** module: a non-binding plausibility lint pack —
arithmetic and physical-plausibility checks distinct from the crate's binding
regulatory rules (e.g. `ratedEnergyWh` vs. `nominalVoltageV × nominalCapacityAh`,
material-composition sums, implausible date/range values). First pack covers
battery, textile, and unsold-goods (15 lints total); each finding carries a
`LintSeverity::{Warning,Notice}` and is phrased as a question, never a
verdict. `no_std`, wasm32-safe. `dpp-domain::Passport` gains
`lint_result: Option<LintResult>` plus a `lint_sector_data()` dispatcher and
`LintResult::compute()` adapter mapping `SectorData` onto the pack.

### Breaking

- **`dpp-domain::Passport` gains `parent_passport_ref: Option<PassportRef>` and
  `component_refs: Vec<PassportRef>`.** Both are `#[serde(default)]`, so existing
  serialized passports deserialize unchanged (absent → `None` / empty) — no data
  migration. *Migration:* Rust code constructing a `Passport` via a struct
  literal must add the two fields (`parent_passport_ref: None,
  component_refs: Vec::new()`).
- **`dpp-digital-link::Gs1LinkType` gains new variants** (`Predecessor`,
  `Successor`, `HasComponent`, `IsComponentOf`). The enum is not
  `#[non_exhaustive]`, so a downstream exhaustive `match` on it must add arms (or
  a `_`).

### Removed

- **`dpp-evidence`** removed from the workspace and dissolved into
  `dpp-engine` — the evidence dossier format and its verification engine are
  a DB-backed engine feature, not a core standard. `AuditEntry` and its hash-chain algorithm
  (`chain_hash`/`verify_audit_chain`) return to `dpp-engine`'s `dpp-types`
  crate. No other published core crate depended on `dpp-evidence`.

## [0.7.0] - 2026-07-07

New crate **`dpp-evidence`** — the evidence dossier wire format and offline
verification engine (`DossierV1`, `verify_dossier_json`). Deliberately free
of BSL-licensed and wasm-unsafe dependencies.

Audit trail wire type (`AuditEntry`) and its hash-chain algorithm
(`chain_hash`/`verify_audit_chain`) promoted from `dpp-engine`'s
`dpp-types` crate into `dpp-evidence::audit` — the shape is
third-party-verifiable, making it part of the standard rather than engine
plumbing (the `dpp-types` module doc had flagged this as a "core-candidate"
since the hash-chain format was introduced). `dpp-types::audit` now
re-exports the type and keeps only the engine-side `AuditRepository`
persistence port.

Every dossier-owned type now rejects unknown fields at deserialization
(`deny_unknown_fields`), and `verify_dossier_json` adds a 9th check,
`input_fidelity`, comparing canonical input bytes against the canonical
bytes of what was actually parsed — this catches content silently dropped
inside tolerant nested types (e.g. an unknown field inside a `dpp-domain`
`TransferRecord`) that field-level strictness alone can't reach. See
`dpp-evidence/spec/dossier-v1.md` for the full format specification.

Golden cross-tests (`dpp-tests/tests/jws_cross_verification.rs`) now pin
agreement between `dpp-crypto`'s JWS signer/verifier and `dpp-evidence`'s
vendored copy across a sign/verify round trip, a full tamper matrix, and
key-rotation resolution — the drift guard for the one deliberately
duplicated piece of logic in the two crates.

### Breaking
- `IdentityPort` gains a new required method, `own_did_document(&self) ->
  Result<serde_json::Value, DppError>` — fetches the implementor's own
  current `did:web` document. *Migration:* every `IdentityPort`
  implementation (production adapters and test doubles alike) must add this
  method; `dpp-crypto::LocalIdentityService` and the HTTP client adapter in
  `dpp-vault` both already do.
- `AuditEntry::new`'s signature changes from taking `&AuthContext` to taking
  a plain `actor: impl Into<String>` — the type moved to `dpp-evidence`,
  which cannot depend on the engine-only `AuthContext`. *Migration:*
  replace `AuditEntry::new(id, action, auth, prev, new)` with
  `AuditEntry::new(id, action, &auth.user_id, prev, new)` at every call site.

## [0.6.0] - 2026-07-06

Internal re-layout of all 8 published crates: every `mod.rs` becomes a pure
index (module docs + `pub use` + `mod` decls only), each public type/trait
moves to its own file. Mechanically enforced going forward by a new CI
tripwire (`dpp-tests::mod_rs_is_pure_index`). The split is path-transparent
everywhere except the one entry below — `cargo public-api` confirms
`dpp-engine` builds and passes its full test suite against this tree with
**zero source changes** on the engine side.

### Breaking
- `dpp-domain::schemas::registry` is removed. The type it held,
  `VersionedSchemaRegistry`, is renamed to live in `schemas::versioned`
  (private module) and re-exported directly at `schemas::VersionedSchemaRegistry`
  — one level shallower than before. *Migration:* replace
  `dpp_domain::schemas::registry::VersionedSchemaRegistry` with
  `dpp_domain::schemas::VersionedSchemaRegistry` (already the path used by
  every internal and engine-side caller, so most consumers need no change).

### Changed
- `dpp-domain`: `passport`, `transfer`, `sector`, `validation`, and `catalog`
  each split into one file per type. The three no-op ("ghost") port
  implementations moved out of the port trait files into a private
  `ports::ghosts` module, re-exported at each port's original path
  (`ports::archive::GhostArchive`, `ports::registry_sync::GhostRegistrySync`,
  `ports::seal::GhostSeal`) — no import changes for existing callers.
- `dpp-crypto`: `keystore` split into `entry`/`store`; credential construction
  moved to `identity::build_passport_credential`.
- `dpp-digital-link`: `digital_link` split into `link`/`gtin`/`qr`; the AAS
  sector dispatch extracted to `aas::sectors::dispatch`.
- `dpp-rules`: the ruleset-bundle format and verification promoted to a
  `bundle` module, gated behind a new `bundle` feature so the crate's
  default (no-feature) build stays `no_std`.
- `dpp-calc`: CO2e and repairability calculators extracted out of their
  `mod.rs` files; repairability thresholds split into one file per concrete
  ruleset (`smartphone`, `laptop`, `displays`, `washing_machine`).
- `dpp-registry`: the single 915-line `registry.rs` split into a `registry/`
  module, one file per concern.
- `dpp-plugin-traits`: `lib.rs` split into `version`/`meta`/`result`/
  `plugin`/`error`.
- `dpp-plugin-sdk`: `lib.rs` split into `abi`/`codec`/`entry`.
- Governance docs (`CLAUDE.md`, `CONTRIBUTING.md`, `GOVERNANCE.md`,
  `SECURITY.md`) consolidated from `docs/agent/`, `docs/governance/`, and
  `docs/project/` to the repo root; the duplicate
  `docs/governance/CHANGELOG.md` removed in favor of this file.

### Added
- `bundle_version: Option<String>` on `dpp-calc::CalculationReceipt`
  (`with_bundle_version` builder) — the signed Compliance-Current bundle
  version that delivered the ruleset, `None` for the built-in baseline
  rulesets. Additive, non-breaking.

## [0.5.0] - 2026-07-04

### Breaking
- `Passport` gains a `seal: Option<SealedEnvelope>` field (`domain::passport`),
  carrying the eIDAS qualified electronic seal applied to the passport, if
  any (`placeholder: true` on the envelope means no legally valid seal
  exists yet). `Passport` is not `#[non_exhaustive]`, so any code
  constructing a `Passport` struct literal directly must add a `seal` field
  (typically `seal: None`); code that only reads existing fields is
  unaffected.

## [0.4.1] - 2026-07-03

### Added
- `homepage = "https://odal-node.io"` on the workspace and all 8 published
  crates, so crates.io shows a Homepage link.
- crates.io/docs.rs/license badges on each published crate's own README (the
  one crates.io renders on the crate page), matching the badge style already
  used in the root README.

## [0.4.0] - 2026-07-03

### Added
- `PassportStatus::Deactivated`: a terminal end-of-life status, reachable from
  `Published` or `Suspended` (`domain::status`). The enum is `#[non_exhaustive]`,
  so this is additive, not breaking, for downstream matches.
- `domain::eol` module: `EolEvent`, `DeactivationReason`
  (`Recycled` / `Destroyed { derogation }` / `Exported` / `Lost`), and
  `DerogationRef` — destroying a product must cite a recognised derogation
  from the ESPR Art. 25 unsold-goods destruction ban.
- `TransferRecord::signing_payload()` (`domain::transfer`): the canonical
  content both operators sign over in a transfer-of-responsibility handshake.
- A port-inventory drift tripwire test (`dpp-tests`) asserting
  `dpp-domain::ports` modules match `docs/architecture/PORTS.md`.

### Changed
- `ports::seal` rustdoc no longer states qualified-seal registration as
  enacted law; hedged as COMPLIANCE-PIN-PENDING until the EU registry API
  spec is published.
- Corrected stale ESPR article citations in `docs/architecture/OVERVIEW.md`
  and the `sector-textile` plugin metadata.
- Removed a stale integration-test table and a dead architecture-doc link
  from the root README.

## [0.3.0] - 2026-07-01

### Breaking
- `Passport.facility_id` replaced by a self-contained `FacilitySnapshot` so a
  published passport survives facility retirement. Consumers reading
  `facility_id` directly must migrate to the snapshot fields.

## [0.2.0] - 2026-07-01

### Breaking
- Sector key `textile-unsold` renamed to `unsold-goods`. Any code matching or
  serialising the old key must update to the new one.
- Electronics `repairabilityScore` schema corrected (wrong type) and versioned
  as new schema `v1.1.0`; consumers pinned to `v1.0.0` are unaffected, new
  data should target `v1.1.0`.

### Added
- `facility_id` filter on `PassportRepository::list`/`count`.
- Official GS1 Digital Link conformance vectors (`dpp-digital-link`).
- Independent Ed25519 cross-verification and DID Core structural tests
  (`dpp-crypto`).
- `validate_strict` fail-closed contract and per-sector schema conformance
  tests (`dpp-domain`).

### Fixed
- ESPR/repairability citations aligned across README, docs, and examples.

## [0.1.1] - 2026-06-27

### Added
- Compliance pipeline extended to carry a compliance result end-to-end.

## [0.1.0] - 2026-06-25

Initial publication to crates.io: `dpp-domain`, `dpp-crypto`,
`dpp-digital-link`, `dpp-registry`, `dpp-rules`, `dpp-calc`,
`dpp-plugin-traits`, `dpp-plugin-sdk`. Built out from an empty workspace in
one pass, crate by crate:

- `dpp-domain`: domain types, `Passport`, sector data, catalog, port traits,
  the transfer-of-responsibility model, versioned schema registry.
- `dpp-crypto`: Ed25519 key management, JWS sign/verify, `did:web` builder,
  verifiable credentials, access policy engine.
- `dpp-digital-link`: GS1 Digital Link parser, link-type negotiation,
  JSON-LD context, AAS mapping.
- `dpp-rules`: ESPR cross-field regulatory rules (`no_std`).
- `dpp-registry`: EU Central Registry interface bridge.
- `dpp-plugin-traits` / `dpp-plugin-sdk`: the Wasm sector-plugin ABI contract
  and guest-side SDK.
- `dpp-tests`: cross-crate integration tests (textile end-to-end, transfer
  of responsibility, access tiers, schema conformity).

Alongside the publishable crates: Wasm sector plugins (`plugins/sector-*`,
released as `.wasm` artefacts, not to crates.io), Criterion micro-benchmarks
(`dpp-benches`, pinned outside lockstep versioning), and the initial
architecture/governance/regulatory documentation set. Internal
workspace-path dependencies versioned and a `LICENSE` bundled per crate
ahead of the crates.io publish.
