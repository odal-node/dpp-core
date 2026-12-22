# Battery gates against the Commission's model

Three gates judge battery passports against the European Commission's published battery model
("DPP Registry - Semantic Data Artifacts", core 1.0.0 and batteries 1.0.0 with the `evb`, `ind` and
`lmt` subgroups) and against CIRPASS-2's battery shapes. They run in
`.github/workflows/battery-commission-oracle.yml`, in their own workflow so that
`cargo build --workspace` never needs a JVM.

**This directory states results. It makes no claim that a passport, or this workspace, conforms to
anything.** The Commission's material is a published model, not an adopted act, and CIRPASS-2's
own disclaimer says its artifacts are not normative.

| Gate | Judge | Input |
|---|---|---|
| V1 | The Commission's JSON Schemas (draft 2020-12), per subgroup and access level (`pub`, `res1`, `res2`, `res3`) | JSON passports |
| V2 | The Commission's SHACL shapes with its vocabularies loaded, same matrix | The same JSON, turned into RDF with the Commission's own JSON-LD contexts |
| V3 | CIRPASS-2 battery shapes 0.4.1 and carbon-footprint shapes (`CIRPASS-2/ontologies-battery`), with its ontology modules and CORE ontology | RDF |

There is no combined schema or shapes file for a whole passport: the Commission publishes one per
level. A whole passport is therefore judged at each level in turn, and by all of a subgroup's shapes
together (`all`).

## Rules for every gate

- **A "valid" over zero focus nodes is "not applicable", never valid.** Every SHACL result reports
  its focus-node count: the distinct nodes of the submitted data that some shape targeted. The
  Commission's shapes target only the passport node, so a conformant passport counts 1. Shape and
  node pairs are not counted.
- **Positive controls must pass**: the Commission's own `tests/conforms/*.json` for each subgroup and
  level (and for `core` and the subgroup-less `batteries` level), with focus nodes above zero; and
  CIRPASS-2's three worked examples under V3.
- **Negative controls must fail, each with its expected message id.** They are derived at run time
  from a conformant control by a small named transformation (`Defects.java`, `Cirpass2.java`), because the
  Commission's files cannot be committed.

  | Planted defect | Base | Expected |
  |---|---|---|
  | `no-content-specification-ids`: remove `contentSpecificationIds` | `pub` of each subgroup | V1 and V2 `SEM-MSG-009` |
  | `no-content-specification-ids-restricted`: the same | `res1` of `ind` | V2 `SEM-MSG-009`; **V1 does not catch it** (see below) |
  | `waste-information-one-item`: keep one of the ten items of `wasteBatteryPreventionManagementInfo` | `pub` of each subgroup | V1 each missing item's own id (nine of them); V2 `SEM-BAT-MSG-046` |
  | `waste-information-as-text`: replace the block by one text, as core stores it | `pub` of `ind` | V1 and V2 `SEM-BAT-MSG-046` |
  | `no-self-discharging-rate`: remove `selfDischargingRateSet` | `res3` and the whole passport of `lmt` | V1 and V2 `SEM-BAT-MSG-078` |
  | `no-unique-product-identifier` (V3): remove every `hasUniqueProductIdentifier` | CIRPASS-2 industrial example | attributes 6, 7 and 8 |

- **Vacuous inputs come out not applicable.** `no-matching-type` gives a passport a root type no shape
  targets (V2). Under V3, the Commission's own conformant passports match no CIRPASS-2 shape,
  because the two models use different namespaces and classes.
- **Template assumptions are not failures.** CIRPASS-2's template asks for a recycled share per metal and a
  carbon footprint, which the Commission's battery model does not carry. A V3 result about either is
  counted apart, and a judgement made only of such results is `TEMPLATE_ASSUMPTIONS_ONLY`. The control
  `no-recycled-content` removes `materialRecycledContent` from the CIRPASS-2 industrial example.

## The baseline

This workspace's own battery passports (one JSON-LD document per embedded battery schema version, and
the fixture, as `jsonld_oracle_corpus` emits them) are judged as emitted and recorded in
`expected.json`. They are not in the Commission's model, so a red baseline is the expected state:

- **V1**: the document is read as JSON against the schema of every subgroup at every level.
- **V2, `as-emitted`**: core's JSON-LD with its own context. Its terms are in core's namespace and it has no
  root type the shapes target, so the answer is `NOT_APPLICABLE` with 0 focus nodes. Nothing was judged.
- **V2, `commission-context`**: the same keys read through the Commission's context, as a consumer holding
  the Commission's model alone would. The passport node is judged (focus nodes > 0) and fails.
- **V3**: as emitted, against CIRPASS-2's shapes: `NOT_APPLICABLE`.

The corpus also holds the Commission projection of each battery subgroup (`projections`, one document per
access level, from `dpp-registry`'s `project_battery`). Each is judged as the subgroup and level it was
projected for: V1 against that level's schema and V2 against that level's shapes, framed through the subgroup's
context chain as the baseline's `commission-context` check is. Its observations are recorded beside the
baseline, and what is left failing is accounted for in the `tracked` rules of `expected.json`: one rule per gap,
each naming the open issues that track it and the message ids it accounts for. A projected document that fails on
an id no rule names fails the run, and so does a rule that names an id no projected document fails on any more,
so the change that closes an issue deletes its rule and the list can only shrink. The self-discharge set, the
remaining capacity and the remaining power of LMT batteries were gaps, closed by the dated series and the measured
values core now stores; their rules are gone and the LMT `res3` document is valid and conformant. The language-keyed
text was the last gap: core held the extinguishing agent, the two reference tests, the ten waste-information items, the
detailed composition and the negative events without a language, so `SEM-BAT-MSG-025`, `-032`, `-034`, `-046` and `-059`
were tracked. Core now stores each as a map from a language tag to the text, the projection emits it, and **the list
is empty**: the twelve projected documents are valid against the schemas and conform to the shapes, each judged on one
focus node at least.

One thing the Commission's own model does is worth knowing when a passport states a text in several languages. Its JSON
Schemas take any number of languages for each of the fifteen language-keyed values, but its SHACL shapes cap the ten
waste-information items, the detailed composition and the not-in-use range's test at **one** language value
(`sh:maxCount 1`), and leave the extinguishing agent, the cycle-life reference test and the negative events open. The
corpus therefore states a second language on the extinguishing agent only.

`SEM-MSG-003` is not a gap: the projection states item level, which Art. 77 of Regulation (EU) 2023/1542
fixes for a battery.

The run fails when a control misbehaves, when an outcome differs from `expected.json`, when an outcome
is not in the file, and when the file holds one that was not made. A baseline entry records the verdict,
the focus nodes and the message ids, not how many results there were, which grows with every field core
adds. A baseline entry flips only when core's own output comes to conform, and the projection is kept apart
from it above. The file is then edited on purpose:

```sh
java -cp ... io.odalnode.oracle.BatteryCommissionOracle ... --record
```

`--record` rewrites only `observations`. The `controls` section is rules, not recorded outcomes, and the
run fails a control whatever `observations` says, so re-recording cannot hide a control that has gone wrong.
It also fails when a rule matches no observation (a control renamed or dropped), and when the corpus holds
no battery passport, so neither can quietly fall out of the run.

## The CIRPASS-2 crosswalk

`crosswalk.json` maps every property path of CIRPASS-2's battery and carbon-footprint shapes to the core path that
carries it, or says why none does. The oracle checks it in both directions on every run, so it cannot go stale
without a red build. **It maps and states; it makes no claim that a passport, or this workspace, conforms to
anything.** CIRPASS-2's shapes are a draft, and its disclaimer says its artifacts are not normative.

### Where the paths come from

The oracle computes the path set from the pinned shapes with Jena (`ShapePaths.java`); no list of paths is kept
by hand. The algorithm is defined once, in that class, and is this:

1. **Roots.** Each node shape that is not `sh:deactivated` and that Jena reports as a target shape, which is
   what the V3 gate judges with, is a root once for each of its targets, named by it: `bat:Battery` for
   `sh:targetClass`, `objectsOf(dpp:hasLCAStudy)` for `sh:targetObjectsOf`. The deactivated carbon-footprint shapes
   (per-stage values, functional unit, compliance declaration, performance class) are not walked. They validate
   nothing today, and a shape that becomes active adds its paths, which then fail as missing.
2. **Paths.** Each `sh:property` is one path: the root's name, then its `sh:path` IRIs in order, compacted with the
   prefixes the shapes declare, joined by `/`. A sequence path contributes its IRIs in order. An
   `sh:alternativePath` is one step, written `(a|b)` with its IRIs sorted, because the data point is the union
   and no alternative is the point alone. Where a property's `sh:qualifiedValueShape` names a `sh:class`, the last
   step carries it, as `dpp:hasProperty[bat:SafetyInstruction]`: the shapes tell the items one property holds apart
   by that class, and without it ten data points would be one path. Paths that come out the same are one path.
3. **Recursion.** The walk continues into `sh:node`, into the qualified value shape, into nested `sh:property`, and
   into every active shape whose `sh:targetClass` is the property's `sh:class` (exactly: no subclass reasoning). It
   also continues, at the node each step of a path reaches, into every active shape that has `sh:targetObjectsOf`
   that step. A shape already on the current chain is not entered again, so a cycle ends. A root that another root
   reaches, and that does not reach it back, has no paths of its own: the path that reached it is the path.
4. **Branches.** The members of `sh:or` are walked as further shapes of the same node. A shape under `sh:not` is
   walked and its paths are paths, but it counts for no requirement.
5. **Refusals.** The run fails, naming the construct and where it was found, on anything the walk does not handle:
   an `sh:` term on a shape that the walk neither reads nor knows to constrain a value only (for example `sh:and`,
   `sh:xone`, `sh:closed`, `sh:sparql`), a path operator (`sh:inversePath`, `sh:zeroOrMorePath`, `sh:oneOrMorePath`,
   `sh:zeroOrOnePath`), an alternative whose member is not an IRI, more than one `sh:class` on a qualified value shape,
   and a target the walk cannot name. Nothing is skipped silently. The controls `unhandled-inverse-path` and
   `unhandled-sh-and` plant two of them.

**Required.** `cirpass2Requires` is true when some property shape that names the path, outside `sh:not`, has
`sh:minCount` or `sh:qualifiedMinCount` of 1 or more. That is the shapes' own cardinality, read as written. It does not
say for which battery category the requirement applies (many are inside an `sh:or` that applies them to one category),
nor that a nested path is owed only once its parent exists, and it does not read the idiom `sh:qualifiedMaxCount 0`
that the shapes use for the recycled share of each declared metal. Each entry's note says where that matters.

### An entry

One entry for each path, sorted by path. Fields:

| Field | Meaning |
|---|---|
| `path` | The path as the walk writes it. |
| `cirpass2Requires` | `true` or `false`. Checked against the shapes. |
| `outcome` | Exactly one of the three below. |
| `core` | For `carried`: the core paths that hold the data point. |
| `reason` | For `not-carried` and `out-of-core`: why. |
| `issue` | Optional, for `not-carried`: the issue that tracks it, as `#number`. |
| `disagreement` | Optional, only where `cirpass2Requires` is true: where core's requirement table does not owe the point as the shapes do. |
| `note` | Optional, for `carried`: how the two differ in value or shape. |

- **carried**: one or more core paths hold the data point. The match is of meaning, not of value: a note says when
  core holds a number of months where the shapes ask for a duration, a text where they ask for an IRI, or one undivided
  figure where they ask for two.
- **not-carried**: no core path holds it, with the reason, and the issue where one tracks it.
- **out-of-core**: the data point is not one a product passport holds (for example a bookkeeping node of CIRPASS-2's
  own model), with the reason. The shapes give no such path today, and the outcome is kept so that one can be recorded.

A core path is `battery:` or `envelope:` then a dotted path from the root of the document, with `[]` for each array
item, as `battery:usageHistory.stateOfCharge[].stateOfChargePct`.

- **`battery:`** is checked against the highest `vMAJOR.MINOR.PATCH.json` under
  `crates/dpp-domain/schemas/battery/`, chosen by version number and not by name. A path through a `oneOf` or a `$ref`
  definition is declared when any alternative declares it. A `$ref` is followed by its whole JSON Pointer into the same
  schema, and any other form is refused. This proves the schema names that member at that position.
  It does not prove the member is required, or that it means what CIRPASS-2's does.
- **`envelope:`** is checked against the JSON-LD context core publishes, which the corpus carries as "the passport
  context". Core has no JSON Schema for the passport envelope, and the context is core's own machine-readable
  declaration of it: its nested terms are held, in both directions, to what the serialiser writes for a passport with
  every member set (`jsonld_envelope_terms.rs`). The context does not say which members are arrays, so an envelope path
  has no `[]`. The members of `productGroupData` are the schema's and are left out. This proves core's context declares
  that key at that position. It does not prove that a passport validates, that the key is required, or that its value
  means what CIRPASS-2's does. No list of envelope keys is kept here.

### What fails

The run fails, naming each case, when:

- `missing-entry`: a path of the shapes has no entry;
- `stale-entry`: an entry names a path the shapes no longer have;
- `unknown-core-path`: an entry names a core path that the current battery schema, or the passport context, does not
  declare, or one with no known prefix;
- `wrong-requires-flag`: `cirpass2Requires` disagrees with the shapes;
- `malformed-entry`: an entry has two outcomes or none, a `carried` entry with no core path, a `not-carried` or
  `out-of-core` entry with no reason, an unknown field, a repeated path, an issue that is not `#number`, or a
  `disagreement` on a path the shapes do not require.

The result is `v3/crosswalk/cirpass2` in `results.json` and `expected.json`: `CONSISTENT`, which `controls.crosswalk`
requires whatever `observations` says, so re-recording cannot hide a broken crosswalk. The counts (paths, carried, not
carried, out of core, disagreements) are the observations `v3/crosswalk/count/...`. Each failure above is also planted
in a copy of the crosswalk and must fail with its own id (`crosswalk-missing-entry`, `crosswalk-stale-entry`,
`crosswalk-unknown-battery-path`, `crosswalk-unknown-envelope-path`, `crosswalk-unknown-prefix`,
`crosswalk-wrong-requires-flag`, `crosswalk-two-outcomes`).

### Requirement disagreements

Where the shapes require a data point that core's requirement table (`dpp-rules`, `passport_content`) does not owe
the same way, the entry's `disagreement` says so and names the row. The oracle checks `cirpass2Requires`, so the
claim about CIRPASS-2 cannot go stale. It does not read the table, which is Rust: the statement about core is the
author's, and so is the count of disagreements. Core's own requirements are never changed by this file. The table covers
the battery data only. Where the carrying field is on the envelope, and core's type leaves it optional, the entry's
`note` says so and it is not counted as a disagreement.

### When CIRPASS-2 or core changes

- **A new commit of the CIRPASS-2 shapes** (edit `cirpass2-pins.txt`): run the oracle. A new path fails as
  `missing-entry`; a removed one as `stale-entry`; a changed cardinality as `wrong-requires-flag`. Add, delete or fix
  the entries, then re-record `expected.json` once for the counts.
- **A new battery schema version**: a core path that the schema no longer declares fails as `unknown-core-path`.
  Re-point the entry at the field that now carries the point. A field that now carries a point which was `not-carried`
  turns that entry into `carried`, and its `reason` and `issue` go.
- **A new envelope member**: add the entry with its `envelope:` path once the context declares it.
- **A path that no core field can carry**: record it as `not-carried` with the reason. Never remove the entry, and never
  change what core requires to make an entry agree.

## Running it

From the repository root, with Java 25, Maven, `jq`, `git` and the Rust toolchain:

```sh
EMIT_JSONLD_CORPUS=1 cargo test -p dpp-tests --test jsonld_oracle_corpus
bash .github/oracle/battery-commission/fetch-inputs.sh target/battery-commission/inputs
mvn -q -B -C -f .github/oracle/battery-commission/pom.xml package
(cd .github/oracle/battery-commission/target/lib && sha256sum --check ../../jars.sha256)
java -cp ".github/oracle/battery-commission/target/classes:.github/oracle/battery-commission/target/lib/*" \
  io.odalnode.oracle.BatteryCommissionOracle \
  --inputs target/battery-commission/inputs --corpus target/jsonld-oracle/corpus.json \
  --expected .github/oracle/battery-commission/expected.json \
  --crosswalk .github/oracle/battery-commission/crosswalk.json \
  --battery-schemas crates/dpp-domain/schemas/battery --out target/battery-commission/results
```

The fetch needs the network, and so does a first build while Cargo and Maven fill their caches. After that
the run works offline. `results.json` in `--out` holds every outcome with the detail behind it.

## What is pinned, and why

- **The Commission's release 1.0.0**: `commission-1.0.0.sha256` holds the sha256 of every entry of the ZIP the
  Commission served until 18 December 2026 (sha256 `46b753cd...`, recorded in
  `crates/dpp-vocab/vocabularies/ec-registry-semantic-artifacts.json`). That day the Commission replaced the ZIP
  behind the same link with release 2.0.0, and the host its artefacts name has no DNS record, so release 1.0.0 is
  read from the copy in `commission-pins.txt` at a full commit. Only the listed files are copied, and a file whose
  bytes differ fails the fetch, so the copy is trusted for nothing. Release 2.0.0 is not judged here yet.
- **CIRPASS-2**: `cirpass2-pins.txt` names the full commits of `ontologies-battery` and `ontologies-docs`;
  the fetch proves the checked-out tree is that commit.
- **Jena 6.3.0** (SHACL): the latest release on Maven Central on 14 December 2026. The SHACL engine
  is the judge.
- **networknt json-schema-validator 3.0.9** (JSON Schema): the Commission's schemas declare draft 2020-12 and
  `$ref` each other by absolute IRIs on a host with no DNS record. This validator implements 2020-12 and
  resolves references through a registry the caller fills, so each schema is registered under its own `$id`
  from the fetched files and nothing is fetched. It lives in the same small JVM tool as the SHACL gate, so
  there is one build, one manifest and one workflow.
- **Every resolved jar** is in `jars.sha256` with its sha256, and the workflow fails on any difference, as the
  SD-JWT oracle does. Move a pin by editing `pom.xml`, rebuilding, and regenerating the manifest from
  `target/lib` (`sha256sum -b *.jar | LC_ALL=C sort -k2`) in the same commit. Maven plugins are pinned by
  version only. `mvn -C` fails on a download that does not match the checksum the repository itself
  publishes, which catches a corrupted transfer but not a repository serving a different artefact.

## How the gates read their input

- **V1**: a message id is attached to each schema failure from the Commission schemas' own non-standard
  `"message": {"type": "SEM-..."}` annotations: the nearest one along the evaluation path (following
  `$ref`), and for `required` the missing property's own. `format` is an annotation, as the draft says.
- **V2**: a plain-JSON passport becomes JSON-LD by merging the scope's context chain (subgroup, batteries, core: each
  `@import`s its parent; the importing context's own terms win, as JSON-LD 1.1 defines it) into one inline
  context and setting the root `@type` the context file carries. The data graph is the passport plus the shapes
  plus the core and battery vocabularies, because the shapes check values against the code lists. A restricted level
  is judged by that level's shapes alone, since the Commission's restricted-level test passports are fragments
  that carry no core data points; the public level adds the core shapes. V2 runs without RDFS closure: every
  outcome was the same with and without it when this oracle was written.
- **V3**: shapes, ontology modules, CORE ontology and data under RDFS, as CIRPASS-2's own validator judges.

## The Commission's and CIRPASS-2's material disagrees with itself: recorded, never fixed

- The Commission's industrial test passport says `batteryCategory electricVehicleBattery`; so do its LMT
  and electric-vehicle ones. The industrial and LMT test passports are identical at every level except the
  one `contentSpecificationIds` entry, and their two context files are byte-identical.
- The schemas `$ref` each other by absolute IRIs on `repository.product-passport.ec.europa.eu`, which has no DNS record.
  They are loaded from the fetched files.
- **No restricted-level JSON Schema requires `contentSpecificationIds`**, while every restricted-level shape does
  (`SEM-MSG-009`). V1 passes a restricted fragment without it; V2 fails it.
- For the ten waste-information items, V1 names each missing item's own id and V2 names the block (`SEM-BAT-MSG-046`).
- The guide's prose says the samples carry granularity `model`, seven of the eight test passports carry `item`, and the
  battery public shape requires `item` (`SEM-MSG-003`). The core test passport carries `model`.
- The CIRPASS-2 validator's auto-match always picks the industrial template; this oracle names the
  gate it runs and does not auto-match.
- Read through the Commission's context, some of core's values are not valid for the datatype the context gives their
  key (`gYearMonth`), and Jena warns once for each; the oracle sets its logger to errors only so that the warnings
  do not bury a result.

## Licences

The Commission's release 1.0.0 is EUPL-1.2 (the `dct:license` of its vocabulary files) and this repository is
Apache-2.0, so nothing of it is committed here: it is fetched at run time, checked file by file, and read.
`commission-1.0.0.sha256` holds only file names and their hashes. CIRPASS-2's two repositories
are Apache-2.0 (their `LICENSE` files) and are fetched the same way; nothing of theirs is committed either.
`expected.json` holds message identifiers and verdicts only. The Commission and CIRPASS-2 are named as the sources
of what is judged.
