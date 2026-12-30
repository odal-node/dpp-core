# Code layout

Where code goes in this repository, and what checks it.

This is a standard, not a plan. Every rule below is either **enforced** by a test in
`crates/dpp-tests/tests/` or explicitly marked **guidance**. There is no third category;
§5 explains why.

§1 says which module a thing belongs in. §2 says how a module is arranged inside. They
answer different questions, and a file has to satisfy both.

---

## 1. The scope rule

Every module sits in exactly one of eight tiers, and **imports may only point up the
ladder**. A module's tier is a fact about what it imports, which is not the same as what
it does (see below).

| Tier | Name | Holds | May import |
|---|---|---|---|
| 1 | vocabulary | Names things, decides nothing. `identifier` | nothing in this crate |
| 2 | value | Value objects with no aggregate of their own. `compliance` `credential` `disclosure` `document` `facility` `field_error` `localized_text` `manufacturer` `material` `operator` `personal_data` `plausibility` `seal` `status` `trusted_list` | tier 1 |
| 3 | reference | The embedded, data-driven registries. `catalog` `instrument` `schemas` | tiers 1 to 2 |
| 4 | composition | The shapes that bring the tiers below together: the passport aggregate, the product-group union, the crate-wide error that wraps any of them, and the calendar that joins the instrument catalog's passport dates to the rules' scheduled changes. `calendar` `error` `passport` `product_group` | tiers 1 to 3 |
| 5 | satellite | Records that hang off an aggregate. `eol` `graph` `product` `transfer` `unsold_goods` | tiers 1 to 4 |
| 6 | policy | Decides something. `access` `lint` `validation` | tiers 1 to 5 |
| 7 | boundary | States what the outside must provide. `ports` | tiers 1 to 6 |
| 8 | adapter | An implementation of a port, shipped as the open-source default. `passthrough` | tiers 1 to 7 |

Imports within a tier are allowed but must stay acyclic, and a second test holds the whole
graph acyclic.

### Eight tiers, because the graph has eight

There were four tiers until 2026-08-26, and four was wrong: it put **sixteen of
twenty-three modules in one tier**, a tier doing no work.

The number is not a matter of taste. Levelling the import graph by longest path gave
seven strata when this was decided, and the eight above hold every import of today. A
tier boundary no edge crosses is a boundary the code does not have; a
tier holding most of the crate explains nothing.

**The ladder is a dependency ordering, not a taxonomy of behaviour.** A module's tier is a
fact about its imports, and the tier name labels the stratum rather than judging the
module. Assigning tiers by feel produced a table the code could not satisfy: `schemas`
was filed under *policy* because it decides whether data conforms, but it imports exactly
one module and sits second from the bottom of the graph. The measurement decides; the
name follows.

**Only tier 8 may import tier 7.** No module in tiers 1 to 7 imports `ports`. The one
tier-8 module is the open-source default adapter. Every other `impl …Port for` lives in
your application.

### The graph must also be acyclic

Two modules in the *same* tier can import each other and pass every direction check, so a
second test walks the module graph and fails on any cycle.

It was written because there was one. `error` held both `DppError`, which wraps a lens
error from `schemas`, and `FieldError`, which `schemas` itself returns. That put `error`
both above and below `schemas`, and the direction check could not see it: the earlier fix
declared `error` "above the ladder", which *exempted* the cycle instead of removing it.

**A cycle usually means one module is two things at different levels.** It was here. The
fix split `field_error` into its own tier-2 module, leaving `error` free to sit above the
deepest thing it wraps.

### Why a ladder and not a diagram

The tiers make one question answerable without argument: *when two modules refer to each
other, which direction is the mistake?* An undirected cycle cannot answer it. Every cycle
has a wrong edge and a right one, and without a rule you can only report that a cycle
exists. That is why an earlier review concluded a module split was impossible: it
measured cycles with no rule for which way they should run.

With the ladder, the wrong direction is named and the count is small. When it was first
applied on 2026-08-25 it found 129 production edges with **five illegal**, four of them
on one type. Those were fixed, the modules rehoused, and the baseline has
been empty since.

One had been missed. The check read `crate::name` and no other form, so `passport`
importing `lint` inside a `use crate::{…}` passed from the first day until 2026-12-24. It
reads every form now, a grouped import, a name `lib.rs` re-exports and a chain of `super::`
that leads to the root, and it fails on a name it cannot place instead of skipping it.

### Rule 0: a type lives under `ports/<x>/` only if that port is its only consumer

This is the test for whether something really is tier 7.

`BackupReceipt` passes: only `BackupCopyPort` touches it, so it belongs beside the trait.
`SealedEnvelope` and `ComplianceResult` fail. Both are fields on `Passport`, so filing
them under `ports/` makes a tier-4 composition import tier 7. They are model values that
were misfiled, and moving the *types* fixes it without touching the aggregate.

The same holds for any tier above the aggregate. `LintResult` is a field on `Passport` and
sat in `lint`, which decides. The value is in `plausibility` now, in tier 2, and `lint`
produces it.

**An aggregate keeps its own invariants.** Enforcing them is what an aggregate is for,
and moving that logic out to satisfy a layer diagram produces an anaemic model: a worse
fault than the one fixed, and an invisible one, because everything still compiles. What
an aggregate may not do is depend on a *service* (a registry, a repository, a client). So
the cut is at the dependency, never at the method.

**Factories are exempt.** An associated function that constructs the type may use a
higher-tier service: `Passport::from_stored(doc, &LensRegistry, &Catalog)` applies schema
lenses to rehydrate a stored record, which is construction, not behaviour. The exemption
is written down because a naive check would flag it.

---

## 2. The rules

### Rule 1: one public type per file, when the type has gravity

A type has gravity when it has its own `impl` blocks, serde derives beyond a plain derive
line, or runs to about 40 lines including docs. Such a type gets its own file, named for
it in snake_case: `FacilitySnapshot` goes in `facility_snapshot.rs`.

A type and its own error enum are *one concept*, so the check does not fire at two.
Three or more public types in a file means the file is no longer about one thing.

**That is a statement about counting, not placement.** Where the error lives is rule 14's
question, and rule 14 wins: once the module has an `error.rs`, the error goes there. The
counting clause covers a module with no `error.rs`: a single type whose error sits with
it, which is common and fine.

### Rule 2: `mod.rs` is a pure index

Module docs, `pub use` re-exports and submodule declarations. It defines nothing, public or
private: no type, trait, function, `impl`, constant or macro. Every `mod.rs` stays
skimmable, and a new item has to go into its own named file as a module grows.

**This is a choice against the Rust Reference**, which encourages `foo.rs` beside `foo/` and
gives its reason: a project full of files called `mod.rs`. Clippy has a lint for either
style and takes no side. `mod.rs` keeps a module in one directory (rule 11), and because it
defines nothing there is rarely a reason to have one open.

### Rule 3: free functions group by verb and domain *(guidance)*

`validation/batch.rs`, not one file per three-line helper. **Not enforced**, on purpose;
see §5.

### Rule 4: a file in a `tests` directory splits when it passes 400 lines

Along the same seams as its source. A test file nobody can navigate is one nobody reads
before changing the code it covers.

**400 is the target; the check fires at 500.** The figure is a judgement about
navigability, not a measurement, and enforcing a judgement to the line causes churn: a
407-line file gets split at whichever seam is nearest, rarely the one a reader wanted.
Write to 400. A file inside the 100-line tolerance conforms and needs no
`LAYOUT-DEVIATION` marker.

**It governs every file inside a `tests` directory under `src/`**, whatever the file is
called: the name no longer says "test", so the directory is what identifies one (rule 7).
The crate-level `tests/` directories (`crates/<crate>/tests/`) are not governed: each
file there is a test binary of its own, and several run past 500 lines today. Splitting
them is a separate piece of work, not something this rule asks for.

### Rule 5: an enum with `impl` gravity is a type under rule 1

State machines like `PassportStatus` count. A small closed enum that exists only as one
parent's field may stay in the parent's file.

### Rule 6: only `lib.rs`, `main.rs` and `test_support.rs` at the `src/` root

A crate's `src/` root holds `lib.rs` (or `main.rs`, for a binary target) and
`test_support.rs` (rule 9), and nothing else. Every other module is a directory, with a
`mod.rs` that is a pure index (rule 2) and a file for each thing it holds (rule 1). There
is no baseline and no exception: a `src/endpoint.rs` is `src/endpoint/mod.rs` plus
`src/endpoint/routes.rs`, and `crate::endpoint::…` reads the same either way.

### Rule 7: a test lives in a directory named `tests`, and nowhere else

- A test that uses only the crate's public API may live in the crate's own `tests/`
  directory (`crates/<crate>/tests/`, `plugins/product-groups/<plugin>/tests/`).
- A test that needs a private item lives in the `tests/` directory of the module it
  tests, `src/<module>/tests/`. The module declares it once, `#[cfg(test)] mod tests;`;
  for `lib.rs` or `main.rs` the crate root's tests are `src/tests/`. `tests/mod.rs` is a
  pure index (rule 2). Helpers that several of its files share go in `tests/common.rs`,
  and fixture data that only those tests read in `tests/fixtures/`. Fixture data that
  non-test code or another crate reads stays where it is.
- **No file or directory inside a `tests/` directory has `test` or `tests` as a word in
  its name**, words being what the `_`s separate. The directory already says it, so a
  file is named for what it checks: `jose/tests/audience.rs`, not
  `jose/tests/audience_tests.rs`, and `jose/tests/oracle/`, not `jose/tests/oracle_tests/`.
  A module-wide test file is named for the item it covers (`keystore/tests/store.rs`).
  This is rule 12 applied to the test tree. Data under `fixtures/` keeps the names its
  upstream gave it, so the Wycheproof `*_test.json` files stay as they are.
- Not covered: doctests, which are documentation and stay in `///`; compile-time
  assertions (`const _: () = …`); and `test_support.rs`, which rule 9 makes scaffolding.

The check fails on `#[test]`, `#[tokio::test]` or `proptest!` in any file under `src/`
outside a `tests/` directory, on an inline `mod tests {` or `mod <name>_tests {`, and on
a `mod <name>_tests;` declaration. A second check fails on any name inside a `tests/`
directory, crate-level ones included, that carries the word.

**Why a directory.** Rule 7 used to keep tests out of source files and leave them beside
the source, and a module's listing filled with them: `dpp-vc`'s `jose/` held 28 test
files next to 19 source files. A directory gives the tests a place of their own and
leaves the source listing about its subject. It is also what lets rule 4 see a test file
by where it is rather than by what it is called.

**Why not the crate's `tests/` alone.** Cargo builds each file there as a separate crate
that sees only the public API, and when this rule was decided at least 104 of the
269 test files under `src/` called a private function of their own module. Moving them
would have meant widening the published API, or rewriting the tests. A module's `tests/`
directory keeps that access, and keeps one unit-test binary per crate.

**Why no `test` word.** A file in `tests/` that says `_tests` repeats its directory,
which is the fault rule 12 names for any other directory. Naming the file for its
subject is also what makes the listing readable: `sd_jwt/claims.rs`, not
`sd_jwt_claims_tests.rs`.

**Any test-named module counts, not only `tests`.** The check matched `mod tests {` alone
until 2026-08-25 and so missed five modules named for their subject
(`mod passport_wire_keys_tests {` and four like it). One of them then fooled a
measurement taken *for this document* into reporting a violation that was only a
fixture, which is why the narrow version was worth widening.

### Rule 8: every file opens with a `//!` module doc

Within the first three lines. A file that cannot say what it is for in one line usually
holds two things.

### Rule 9: shared test scaffolding is `test_support.rs`

One name, one place: the crate root, feature-gated. Not `fixtures.rs`, not `helpers.rs`.
It is the one file rule 6 allows beside `lib.rs`, because scaffolding that is hard to
find gets rewritten instead of reused.

**It is scaffolding, not a test file.** Other crates' tests import it, so it ships
behind a feature and sits outside every `tests/` directory, and it holds no `#[test]`.
Helpers that only one module's tests use are not scaffolding: they go in that module's
`tests/common.rs` (rule 7).

Scaffolding that needs more than one file is the directory `test_support/` (rule 11), with
each product group's sample in a file of its own (rule 16).

### Rule 10: integration tests are named for their kind *(guidance)*

In `crates/dpp-tests/tests/`, a **tripwire** (a test that asserts a structural or
documentary rule rather than behaviour) is named for the rule it checks: `layout` for this
document, and otherwise `domain_concerns`, `ports_inventory`, `mod_rs_is_pure_index`,
`open_product_group_lane`, `provisional_schema_marker`, `schema_conformity`. Behavioural
tests are named for the behaviour (`battery_end_to_end`, `access_gatekeeping`,
`transfer_of_responsibility`).

Neither kind carries the word `test`: the directory says it already (rule 7), and
`layout::rule_7_no_test_word_inside_tests` fails on a crate-level file that does.

They fail for different reasons and are read by different people: a red tripwire means
the repository drifted from its own rules, and a red behavioural test means the code is
wrong.

> **Why a naming convention and not a directory.** Cargo discovers test binaries only
> from `.rs` files at the top level of `tests/`. Moving these into `tests/tripwires/`
> would need an explicit `[[test]]` entry per file in `Cargo.toml`, and a tripwire that
> silently does not run because someone forgot an entry is worse than a flat directory.
> Auto-discovery is the safer property; the name does the grouping.

### Rule 11: one file for a concept; two files means a directory

A concept that fits in one file is a file. As soon as it needs a second (an error type, a
test file, a helper), it becomes a directory:

```text
<concept>/
├── mod.rs        always: a pure index (rule 2)
├── error.rs      optional: only if this module owns an error nothing else shares
├── tests/        when it has unit tests: a pure index and one file per subject (rule 7)
└── <part>.rs     one file per public type with gravity (rule 1)
```

**Only `mod.rs` is constant.** `error.rs` and `tests/` appear when the module needs
them, and a module whose errors are shared with its siblings uses the one at the level
where the sharing happens (rule 15). Beyond those names each directory carries whatever
its subject needs; the fixed names exist so that the *rest* of the listing is the subject.

**The rule applies at every depth.** `identifier/` is not a folder of loose files:
`gtin/`, `gln/` and `commodity_code/` are each their own module in this shape. A part
two of them share sits at their nearest common parent, not in either (rule 15). The GS1
check digit `Gtin` and `Gln` both use went further out still, to
`dpp_rules::common::identifier`, because the plugin SDK uses it too.

**A module that has a directory keeps all of itself inside it.** `foo.rs` never sits
beside `foo/`, at any depth under any `src/`, the `tests/` trees and the binaries'
directories included. When a leaf module gains a `foo/tests/`, it becomes a directory
like any other: `foo/mod.rs` is the index, and what the file held moves to a part named
for it (`foo/key.rs`, never `foo/foo.rs`, which rule 12 forbids). A `foo.rs` beside
`foo/` reads as two concepts that happen to share a name, and a reader has to open both
to learn that they are one. Moving the file changes no path: the part is a private
module and `mod.rs` re-exports what was public, so `crate::foo::Item` stays where it was.

The shape makes a module skimmable without opening it. Every directory draws on the same
three fixed names, `mod.rs`, `error.rs` and `tests/`, so anything else in the listing is
a `<part>.rs`, and the parts are the subject.

### Rule 12: a file never repeats the name of its directory

The path is already the namespace. `battery/data.rs` reads `battery::data` at every call
site; `battery/battery_data.rs` reads `battery::battery_data` and says the word twice.

It applies to directories too: `ghosts/archive.rs`, not `ghosts/ghost_archive.rs`.

### Rule 13: hyphens outside module paths, underscores inside

Crate directories, plugin directories and data directories use `-` (`crates/dpp-domain/`,
`product-groups/`, `document-schemas/unsold-goods/`), and so do data files (`unsold-goods.json`).
Module directories and every `.rs` file use `_`.

This is not taste. A directory under `src/` **is** a Rust identifier, and identifiers
cannot contain a hyphen: `mod product-group;` does not parse. Reaching a hyphenated
directory needs `#[path = "…"]` on every module, which breaks editor navigation for
nothing.

So one concept is correctly spelled two ways, and both are in the tree:
`dpp-domain/product-groups/` is data on disk, and `dpp-aas/src/product_groups/` is a
module path.

### Rule 14: an error lives in an `error.rs`, never in the type's own file

A module's failure modes are part of its contract and should be readable in one file
without reading the module. *Which* `error.rs` is rule 15's question: the module's own if
it owns the error, the nearest shared parent's if it does not.

`error.rs` is therefore **optional per module**. A module with no errors of its own gets
no empty one, and a module whose error is shared gets no duplicate.

The crate-wide `error/` is a tier-4 module (§1) and holds `DppError`. The field-error
types, `FieldError` and `ValidationErrors`, are a module of their own, `field_error/`, in
tier 2.

### Rule 15: a shared thing lives at the nearest common parent of its users

This is the placement rule; rules 14 and 3 are special cases of it.

A type used by **one** module belongs *in* that module. A type used by **several
siblings** belongs in their nearest common parent, as `common/` where the parent already
holds subjects of its own. A type is never duplicated across siblings, and never hoisted
higher than the level where the sharing happens.

Both halves matter, and the second decays quietly:

- **Too low** is duplication. Two siblings declaring the same error or the same enum is
  one concept with two homes, and eventually two behaviours.
- **Too high** is a false claim of generality. A shared bucket says *these are the things
  many of us use*; putting one sibling's type there makes that untrue for everything else
  in it, and the next person adds to the bucket because that is what it seems to be for.

**One name means one type in a crate.** Two public types of the same name in two files are
either one concept with two homes, or two concepts that a reader of a call site cannot tell
apart. Merge the first kind and rename the second.

The second failure was in this crate, which is where the rule comes from. A directory
`product_group/enums/` said it held enums shared by more than one product group. Measured
on 2026-08-25: **nine enums, one of them shared**. Four were battery-only, two
electronics-only, and two were used by no product group. The directory is gone: each enum
is with its group, and what several groups use is in `product_group/data/common/`.

**A "reusable" type that only one caller uses is not shared. It is misfiled.**

### Rule 16: a product group is named in its own files

What is specific to one product group is in that group's own file or directory: its data,
the rules between its fields, the content its act asks for, its lints, its schema lenses,
its AAS mapper and template, its calculators. That file names no other group. A shared
file names none, so a change for one group never touches a file the others depend on.

Shared code learns about a group by asking. `ProductGroupPayload` is the list of questions,
it has no default answers, and each group answers in its own file. A helper that several
groups use is shared and stays in `common/` (rule 15), and it names none of them.

**One kind of shared file may name groups: one that lists them, or picks one and hands
over to it.** Something has to say which groups there are. Those files are in the
`DISPATCH` list of the check, each with what it does, and an entry that is no longer
needed fails. A file that also decides something for the group it picked does not belong
on that list.

A word can have another meaning: a phone has a battery, and a toy can be made of textile.
The check has a list for those too, with the meaning.

---

## 3. Deviations are allowed, and counted

A file that knowingly breaks an enforced rule carries a marker on its own line:

```rust
// LAYOUT-DEVIATION(rule 15): <the reason, in one line>
```

It excuses the file from that rule and from no other; a file that breaks two carries two.
It stays visible: the marker is greppable, and reviewing the markers periodically is how
the rules get revised rather than quietly abandoned. A marker that names no rule fails, and
so does one whose file no longer breaks the rule. Rule 2 has no marker, since moving an item
into a named file is always possible, and rule 16 has the lists of its own check.

Until 2026-12-24 a marker excused its file from every rule. Two of the ten excused nothing,
and one hid a second violation behind the one it explained.

A rule with no escape hatch is deleted the first time it is inconvenient. A rule with a
*counted* escape hatch survives.

---

## 4. What enforces what

Every enforced rule except rules 2 and 16 lives in `crates/dpp-tests/tests/layout.rs`, one
or two tests each, sharing one directory walk. Rule 2 has its own file because it predates
the rest, and rule 16 because it carries its lists of exceptions.

| Rule | Test | Fails when |
|---|---|---|
| 1, 5 | `layout::rule_1_one_public_type_per_file` | a source file declares 3 or more public types |
| 2 | `mod_rs_is_pure_index` | a `mod.rs` defines an item, public or private |
| 3 | none | *guidance only* |
| 4 | `layout::rule_4_tests_files_are_navigable` | a file in a `tests/` directory under `src/` exceeds 500 lines (400 target plus 100 tolerance) |
| 6, 9 | `layout::rule_6_only_lib_rs_at_src_root` | a crate has a `.rs` in its `src/` root other than `lib.rs`, `main.rs` or `test_support.rs` |
| 7 | `layout::rule_7_tests_live_in_a_tests_directory` | a file under `src/` outside a `tests/` directory holds a `#[test]`, `#[tokio::test]` or `proptest!`, an inline `mod tests {` or `mod <name>_tests {`, or a `mod <name>_tests;` declaration |
| 7 | `layout::rule_7_no_test_word_inside_tests` | a file or directory inside any `tests/` directory, crate-level ones included, has `test` or `tests` as a word in its name (`fixtures/` excepted) |
| 8 | `layout::rule_8_every_file_has_module_docs` | a `.rs` file has no `//!` in its first three lines |
| 10 | none | *guidance only* |
| 0 | `layout::rule_0_tier_imports_point_up` | a module imports a higher tier, is missing from the tier table, or names something below the crate root that the check cannot place |
| 0 | `layout::rule_0_module_graph_is_acyclic` | two modules import each other, directly or through a chain |
| 11 | `layout::rule_11_an_outgrown_concept_is_a_directory` | two files in one directory share a stem prefix (`gtin.rs` beside `gtin_check_digit.rs`) |
| 11 | `layout::rule_11_a_module_with_a_directory_is_a_directory` | a `foo.rs` sits beside a `foo/` directory, anywhere under a `src/` |
| 12 | `layout::rule_12_no_name_repeats_its_directory` | a filename begins with its parent directory's name |
| 13 | `layout::rule_13_hyphens_outside_module_paths` | a `-` appears under `src/`, or a `_` in a crate or data directory |
| 14 | `layout::rule_14_errors_live_in_error_rs` | a `pub enum …Error` is declared outside an `error.rs` |
| 15 | `layout::rule_15_shared_means_shared` | a type in a shared parent has fewer than two consumers among its siblings |
| 15 | `layout::rule_15_one_name_is_one_type` | two files of a crate declare the same public type name |
| 16 | `product_group_isolation` | the code of a file under `src/` names a product group that is not its own, or an exception on the lists is no longer needed |
| §3 | `layout::every_marker_names_a_rule_the_file_breaks` | a marker names no rule, gives no reason, or excuses its file from a rule it does not break |

The crates and plugins each test scans are **discovered from the directory tree**, not
listed. A hard-coded roster is how a new crate ends up unchecked, which is the failure
these tests exist to prevent.

Three of these checks are **proxies**, like rule 1's, and the document says so rather than
implying the test is the rule:

- **Rule 11, the stem-prefix check.** A test cannot tell whether two files are one concept. It can tell that
  `gtin.rs` sits beside `gtin_check_digit.rs`, which is what an outgrown concept looks
  like from outside.
- **Rule 15.** "Shared" is a claim about intent, so the check reads a roster of bucket
  names rather than discovering them. It counts *distinct siblings*, not mentions, and
  does not count a `mod.rs`: re-exporting a type is indexing it, not using it, and
  counting the index would make every bucket look shared one level up.

- **Rule 16.** The check sees that a file names a group. It cannot tell handing over from
  deciding, so whoever adds a file to its `DISPATCH` list says what that file does, and a
  review reads it.

**Rule 1's check is a proxy, not the rule.** It fires at three public types because a type
plus its error is idiomatic and should not need a marker. Two unrelated types in one file
still break rule 1; the check cannot tell related from unrelated and does not pretend to.

### The baseline

Each check carries an explicit list of the files that already violate it, in the test
file itself. Those are allowed. **Anything not on the list fails.** The rules bind all new
and moved code from the day they landed, while the existing backlog is worked through
separately, and the list shrinking is the visible measure of that work.

Entries are removed as files are fixed. **Never add to a baseline** to make a build green.
That is what the deviation marker is for, and unlike a baseline entry, a marker has to
state a reason.

---

## 5. Why every rule is either enforced or labelled guidance

This standard existed before this document, as five numbered rules. Exactly one had a
test, and that one had **zero** violations. Every other rule had many: twelve oversized
test files, two files with twelve public types, twenty-six files with no module doc,
seventy-one inline test modules.

The rules were not wrong and nobody ignored them on purpose. Nothing checked them, and an
unchecked rule is a preference that loses to deadlines.

Rule 3 stays guidance because it cannot be tested without a definition of "verb and
domain" that people would agree on. Rule 10 stays guidance for a similar reason: a test
could assert that every file in `tests/` is on a known list, but the list would be
hand-maintained, so it would catch a *rename* and miss what matters, a tripwire named as
though it were behavioural. Both are labelled guidance rather than promoted, because an
unenforceable rule in a list of enforced ones teaches readers that the list is decorative.

**A check is not trusted until it has been seen to fail.** Introduce a violation, watch it
go red, revert. A check nobody has watched fail may not be wired up at all.

---

## 6. Scope

§2's rules govern `crates/*/src/` and the `src/` of every crate below `plugins/`. §1's tiers are those of `dpp-domain`,
the crate that grew a cycle. Rule 13 reaches further, because it is about directory
names rather than code: it also governs `crates/`, `plugins/` with what is in it, and the data directories
beside them. Rule 7's naming check reaches the crate-level `tests/` directories as well,
since a `_tests` file is as redundant there as under `src/`; rule 4 does not.

### Most layout changes are invisible. The scope rule is not.

A move within a module is internal, and `pub use` in `lib.rs` keeps the public path
stable. That holds for rules 1 to 14 and is the normal case. Rule 16 can move a public
path as well, when a group's item sat in a shared module.

**§1 is the exception, on purpose.** Placing a module in its tier can mean it stops being
where it was: dissolving a wrapper module renames every path beneath it, and every caller
that imports one of those paths breaks.

That cost is accepted, not hidden. Compatibility re-exports would keep it quiet, and they
are refused on purpose: two ways to reach the same type is the condition this standard
exists to end, and a shim outlives its migration by years. The migration path is the
CHANGELOG instead: the move is listed under **Breaking** with each old path and its new
one, so downstream code updates its imports once, mechanically.

**A tier move is therefore a breaking change and is versioned as one.** A layout change
that alters the public API for any *other* reason is not a layout change.
