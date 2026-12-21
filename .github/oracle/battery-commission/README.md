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
so the change that closes an issue deletes its rule and the list can only shrink. The gaps are:

- **#787** and **#814**: `SEM-BAT-MSG-046`, the waste information as ten items.
- **#788**: `SEM-BAT-MSG-078`, the dated self-discharge set of LMT batteries.
- **#814**: language-keyed text, which core holds without a language: `SEM-BAT-MSG-025` (extinguishing agent),
  `SEM-BAT-MSG-032` (cycle-life reference test), `SEM-BAT-MSG-034` (the not-in-use range's test, which the
  model requires with its range) and `SEM-BAT-MSG-059` (detailed composition).
- **#810**: typed related resources, which core holds only as a reference: `SEM-BAT-MSG-045` (EU declaration of
  conformity) and `SEM-BAT-MSG-060` to `063` (spare-part details, dismantling information, safety measures and
  compliance test report results).
- **#811**: `SEM-BAT-MSG-075` and `SEM-BAT-MSG-076`, the remaining capacity and power of LMT batteries, which the
  model states in ampere hours and watts where core holds percentages. They are optional for the industrial
  subgroup, which passes V1, and mandatory for LMT.

`SEM-MSG-003` is not among them: the projection states item level, which Art. 77 of Regulation (EU) 2023/1542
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
  --expected .github/oracle/battery-commission/expected.json --out target/battery-commission/results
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
