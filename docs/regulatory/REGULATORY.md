# Regulatory implementation status

<!-- BOUNDARY-EXCEPTION(taxonomy): "Phase 1" and "Phase 2" are the stages of Regulation (EU) 2023/1542 Art. 8(2) and 8(3), not a roadmap. -->

The single reference for why a rule module holds real logic or a placeholder. Each entry
gives the legal basis, what is and is not settled, and the condition that unblocks
implementation.

---

## Status labels

**Implemented:** rule functions exist in `dpp-rules`, are tested, and are called by the
relevant plugin or domain adapter.

**Pending:** the regulation is in force, but the specific threshold or methodology sits in a
delegated act that has not been adopted. The module holds constants or stubs and a comment
citing this document.

**Schema change needed:** the rule is known, but the current schema cannot carry the data it
would check.

**Not mandated:** there is no EU passport requirement for this product group yet. A
placeholder module makes the directory structure explicit about what will be needed.

---

## Batteries: Regulation (EU) 2023/1542

### `batteries/chemistry/`: implemented

| Rule | Threshold | Legal basis | Status |
|---|---|---|---|
| Mercury prohibition | more than 0.0005 % by weight is prohibited | Art. 9; Batteries Directive 2006/66/EC Art. 4(1) | In force since 2008 |
| Cadmium prohibition (portable) | more than 0.002 % by weight is prohibited | Art. 9; Batteries Directive 2006/66/EC Art. 4(2) | In force since 2008 |
| Operating temperature range | `minC` must be below `maxC` | Annex XIII (cross-field coherence) | Always applicable |

The mercury and cadmium thresholds come from the old Batteries Directive and are carried
forward explicitly into Regulation (EU) 2023/1542. They do **not** depend on any delegated
act. The exceptions for emergency and alarm systems and medical devices are being phased
out under Art. 88.

The operating temperature check has no regulatory threshold: it is a data-coherence rule
that JSON Schema cannot express across two fields.

**When to update:** only if Art. 9 is amended by a later regulation.

---

### `batteries/recycled_content/`: implemented, first binding in 2031

The Art. 8(2) and 8(3) recycled content targets are **settled law**: they are in the
regulation text itself, not in a delegated act. Neither phase is in force yet. Art. 8(2) and
8(3) both point to **Annex VIII** (technical documentation) as where the share must be
demonstrated.

| Metal | Phase 1 (from 18 Aug 2031) | Phase 2 (from 18 Aug 2036) | Measured in |
|---|---|---|---|
| Cobalt | 16 % | 26 % | active materials |
| Lead | 85 % | 85 % | the battery |
| Lithium | 6 % | 12 % | active materials |
| Nickel | 6 % | 15 % | active materials |

**Scope.** Phase 1 covers industrial batteries over 2 kWh (except those with exclusively
external storage), EV batteries and **SLI batteries**. Phase 2 adds **LMT batteries**.
Portable batteries are out of scope throughout. SLI is *in* Phase 1 scope; an earlier
version of this table wrongly excluded it and wrongly placed LMT in Phase 1.

**Dates.** 18 August, not 1 January. An earlier version of this table had both phase dates
wrong by seven and a half months.

The module exposes `art8_shortfalls_2031` and `art8_shortfalls_2036` (renamed from
`annex_x_shortfalls_*` on 2026-07-25, when the citation was corrected). The battery plugin
calls the one whose phase governs the battery, by the day it was placed on the market. A share
below a minimum that binds the battery makes it `NON_COMPLIANT`. A battery placed earlier gets a
warning and stays `NOT_ASSESSED`, so nothing has to change when 2031 arrives.

Two batteries get a warning whatever their date, because the data leaves open whether the minimum
binds them: an industrial battery, which may have exclusively external storage, and one whose
chemistry does not say by its name that it contains the metal, since a minimum only binds a battery
that does. That is a chemistry `known_chemistry_metals` does not know (`LiFePO4`, where it knows
`LFP`), and the cobalt of a `NiMH` or `NiCd` battery, which is usual and not certain.

**Art. 8(1), the declaration duty, is modelled.** Separate from the minimums above, it
requires documentation of the *actual* shares, with no minimum, from 18 August 2028
(industrial over 2 kWh, EV, SLI) and 18 August 2033 (LMT), "or 24 months after the date of
entry into force of the delegated act …, whichever is the latest". Annex XIII point 1(e)
makes that documentation publicly accessible passport content.

Because the date is conditional and the act is unadopted, `art8_declaration_duty_for`
returns one of three answers rather than a yes or no: `NotYetDue` before the floor (certain,
since the real date can only be the floor or later), `Undetermined` on or after it, and
`NotCovered` outside scope.

Art. 8(1) also requires the shares "for each battery model **per year and per manufacturing
plant**". A percentage without both anchors is not the Art. 8(1) declaration, so schema
v2.3.0 adds `recycledContentReportingYear` to pair with the existing `manufacturingPlace`,
and the battery plugin flags shares declared without it.

**When to update:** only if Art. 8 is amended by a later regulation, or when the Art. 8(1)
methodology delegated act (due 18 August 2026) is adopted.

---

### `batteries/degradation/`: pending delegated act

Two regimes on two timelines; only the second is pending.

**Already in force.** Art. 10(1) (since 18 August 2024) requires industrial batteries over
2 kWh, LMT and EV batteries to come with a document carrying the Annex IV Part A parameters.
Art. 14(1) (since 18 August 2024) requires the Annex VII parameters to be held in the battery
management system. Both are declaration duties, not thresholds.

**Pending: minimum values, Art. 10(5).**

| Scope | Delegated act due | Minimum values apply from |
|---|---|---|
| Industrial over 2 kWh (except exclusively external storage) | 18 Feb 2026 | 18 Aug 2027 |
| LMT batteries | 18 Feb 2027 | 18 Aug 2028 |

Both application dates are conditional: Art. 10(2) and (3) read "or 18 months after the date
of entry into force of the delegated act, whichever is the latest".

**Art. 10(6) is not the empowerment.** It lets the Commission amend the Annex IV *parameter
list*. An earlier version of this document cited it for the minimum values; corrected
2026-07-25.

**Art. 10(4)** disapplies paragraphs 1 to 3 for batteries prepared for re-use, repurposed or
remanufactured that were placed on the market before the obligations applied, so a
determination depends on the original placing-on-market date.

**Annex VII Part A is modelled** (schema v2.2.0, `BatteryData::state_of_health`). It is two
disjoint lists, so the type is a sum, not a struct of optionals:

| Category | Parameters |
|---|---|
| Electric vehicle | state of certified energy (SOCE), and nothing else |
| Stationary storage and LMT | remaining capacity and evolution of self-discharging rates (unconditional); remaining power capability, remaining round trip efficiency, ohmic resistance (each "where possible") |

**Annex VII Part B (expected lifetime) is modelled too** (schema v2.4.0,
`BatteryData::expected_lifetime`): date of putting into service ("where appropriate"),
energy throughput, capacity throughput, tracking of harmful events, and the number of full
equivalent charge-discharge cycles.

**Part B is narrower than Part A.** Part A names *"electric vehicle batteries, stationary
battery energy storage systems and LMT batteries"*; Part B names only the latter two. An EV
battery reports a state of health but **no** expected-lifetime parameter set; see
`annex_vii_part_b_applies_to`.

Part B item 4 lists its harmful events *"such as"*, so that set is illustrative and every
member is optional. An implementation that tracks a further event type is conforming, not
extending.

`expectedLifetime` (measured, per item) is `individual` under Annex XIII point 4(d). It is
deliberately distinct from `expectedLifetimeCycles`, the model-level design figure Annex
XIII point 1(j) makes **public**.

`dpp_rules::batteries::degradation::annex_vii_parameter_set_for` maps a battery type to the
applicable Part A list. Portable and SLI return `None`: Art. 14(1) names only stationary
storage, LMT and EV batteries.

Annex XIII point 4(b) puts state of health in the individual-battery set, so `stateOfHealth`
and the deprecated `stateOfHealthPct` both carry the `individual` disclosure class:
legitimate-interest holders see them, authorities do not. Before v2.2.0 neither field was
classified, so both defaulted to public.

The flat `stateOfHealthPct` cannot represent either list. Schema v3.0.0 no longer has it, and a
passport of an earlier version keeps it.

**When to update:** when the Art. 10(5) delegated acts are published. Then implement the
minimum values here, keyed by battery category, and switch the battery plugin from
`NOT_ASSESSED` to a real determination for the affected categories.

---

### Battery carbon footprint class: pending delegated act

The battery schema carries `carbonFootprintClass`. Art. 7(2) defines **no class labels**: it
defers the classes to a **Commission Delegated Regulation under Art. 7(2)** that has not
been adopted. The calculation methodology the classes are read against is a separate
delegated act, under Art. 7(1), fourth subparagraph, point (a). Art. 7(2) also requires the
Commission to "review the number of
performance classes and the thresholds between them, every three years". The schema therefore
lists no labels: the class is an opaque string carried with the ruleset id and version that
produced it.

**Not in `dpp-rules` scope.** Assigning a class is a calculation, not a cross-field
validation rule. When the delegated act is published, implement the class boundaries in
`dpp-calc`, not here.

---

## Textiles: the ESPR textile delegated act

### `textiles/fibre/`: implemented

| Rule | Logic | Status |
|---|---|---|
| Fibre sum | Percentages sum to about 100 % (± 2 percentage points) | Implemented |
| Per-fibre range | Each `pct` in [0, 100] | Implemented |
| Country of origin | A valid ISO 3166-1 alpha-2 code | Implemented |

These are structural data-coherence rules derived from the schema. They do not depend on a
specific delegated act.

---

### `textiles/care.rs`: schema change needed

The textile schema carries `careInstructions` as a **free-text string**. There is no
structured list of care symbols, so cross-field validation of ISO 3758:2012 symbol codes
cannot apply until the schema adds a structured field.

ISO 3758:2012 is published and its symbols are well defined. The blocker is schema design,
not regulation.

**When to update:** when the textile schema adds a structured `careSymbols` array (for
example `[{category: "washing", tempC: 40}, ...]`). Then implement:

- `washing_temperature_valid(temp_c)`: allowed values 30, 40, 60, 70, 95
- `care_treatment_valid(treatment)`: validates against the ISO 3758 symbol set
- a cross-field rule: a declared washing temperature needs a washing method too

---

## Electronics: Regulations (EU) 2023/1670 (ecodesign) and 2023/1669 (energy labelling)

### `electronics/spare_parts.rs`: schema change needed

The electronics schema carries `sparePartsAvailable` as a boolean (or null). There is no
availability *period* field, and period-based rules cannot be checked against a boolean.

One period has been read from its act. Regulation (EU) 2023/1670, Annex II (consolidated text
of 20 June 2025), requires the listed spare parts to be available to professional repairers
until **at least 7 years after the date of end of placement on the market**, for
smartphones, other mobile phones, cordless phones and slate tablets. The period runs from
the day the last unit is placed on the market, which no field states either.

**No other period is given here on purpose.** Those for household appliances and displays are
set in acts of their own, among them Regulations (EU) 2019/2019, 2019/2021 and 2019/2022,
which have not been read for this project. An earlier version of this page listed figures for
them that nobody had checked against the acts. Do not use them.

**When to update:** when the electronics schema can state the period. Read each act first, and
record each period against the point it comes from.

Then implement a spare-parts period check here, keyed by the `productCategory` values in
the schema. It returns a typed error enum, not a `String`, so callers can match on the
reason.

---

## Metals

### `metals/aluminium/`: CBAM benchmarks implemented, no passport mandate

| Rule | Threshold (kg CO₂e per t) | Status |
|---|---|---|
| Primary route | ≤ 10 000 | CBAM benchmark, **not** a passport mandate |
| Secondary (recycled) route | ≤ 1 000 | CBAM benchmark, **not** a passport mandate |
| Mixed route | ≤ 5 000 | CBAM benchmark, **not** a passport mandate |

CBAM (EU 2023/956) covers embedded-carbon reporting for aluminium imports, but sets no
production-level CO₂e threshold that creates a passport obligation. The thresholds above are
industry and CBAM reference values.

No delegated act requires an aluminium passport yet. The ESPR Working Plan 2025–2030
(COM(2025) 187) gives aluminium an indicative adoption year of 2027.

`co2e_within_route_threshold` compares a figure with them. The `product-group-aluminium` plugin
does not call it: exceeding a benchmark breaks no law, so the plugin records the figures and
returns `NOT_ASSESSED`. When a mandate is adopted, update the constants here and make the plugin
call the function.

**When to update:** when an ESPR delegated act sets mandatory CO₂e thresholds for the
aluminium passport.

---

### `metals/steel.rs`: reference intensities only, no passport mandate

No steel passport mandate is in force. CBAM (EU 2023/956) covers embedded-carbon reporting
for steel imports but sets no per-tonne CO₂e threshold that creates an obligation.

Reference CO₂e intensities per route (worldsteel and IEA figures, not mandated thresholds):

| Route | Typical range (t CO₂e per t steel) |
|---|---|
| `blast-furnace` (BF-BOF) | 1.8 to 2.5 |
| `electric-arc` (EAF, scrap-based) | 0.3 to 0.7 |
| `direct-reduction` (DRI-EAF) | 0.1 to 1.4 |

The `product-group-steel` plugin exists and validates structure and records metrics, but
`dpp-rules` has no steel compliance-checking function yet, only the reference constants
above. The plugin returns `NOT_ASSESSED`, as aluminium's does.

**When to update:** when an ESPR delegated act sets mandatory CO₂e thresholds for the steel
passport. Then implement `co2e_within_route_threshold` here (modelled on the aluminium one)
and switch the plugin from `NOT_ASSESSED` to a real determination. The plugin already exists,
so only the rule function and the plugin's determination call change.

---

## Placeholder product groups

### Construction: `construction/mod.rs`

| Regulation | Status | Passport mandate |
|---|---|---|
| EU CPR 2024/3110 (Construction Products Regulation) | In force | Undated: the delegated act under Art. 75(1) is not adopted, and Art. 22(7) sets the passport date at its entry into force plus 18 months |

No cross-field rules can be implemented until delegated acts under CPR 2024/3110 set passport
field requirements and compliance thresholds per construction product family (cement,
aggregates, structural steel elements and so on).

**When to update:** when the first CPR 2024/3110 delegated act with passport data
requirements is published. Add a sub-module per product family (for example
`construction/concrete.rs`, `construction/structural.rs`), following the battery
sub-modules.

---

### Toys: `toys/mod.rs`

| Regulation | Status | Passport mandate |
|---|---|---|
| EU Toy Safety Regulation 2025/2509 | In force | From 1 August 2030 |

The CE marking check, the one hard rule available today, lives in the `product-group-toy`
plugin rather than in `dpp-rules`, because it reads a single field. Art. 17 requires the marking
on every toy, and the Regulation applies from 1 August 2030 (Art. 59), so a toy without it is
`NON_COMPLIANT` when it was placed on the market from that day on, and gets a warning otherwise.
There are no cross-field rules to implement in `dpp-rules` until the passport's data
requirements are specified.

**When to update:** when the data requirements for the toy passport under Regulation (EU)
2025/2509 are published.

---

### Detergents: `chemicals/surfactants/`

| Regulation | Status | Passport mandate |
|---|---|---|
| EU Detergents Regulation 2026/405 | Applies from 23 September 2029 | From the same date (Art. 21(1)) |

The module checks that each surfactant states one of the four concentration bands. That is a
check of the data, not of the product.

Art. 4(1) requires surfactants to be biodegradable. The `product-group-detergent` plugin warns
about each one declared not to be, and gives no verdict: Art. 4(2) exempts active substances
used as disinfectants under the conditions it lists, and the data does not say whether a
surfactant is one.

**When to update:** when the schema states whether a surfactant is such a substance.

---

## Other modules

| Module | What it answers | Source |
|---|---|---|
| `batteries/passport_scope.rs` | Whether a battery owes a passport: LMT, electric-vehicle, and industrial above 2 kWh, from 18 February 2027 | Regulation (EU) 2023/1542 Art. 77(1) |
| `batteries/passport_content/` | Which data points a battery of a given category must, may or must not state | Annex XIII, by the Commission's guidance on data points by category, version 5 (23 December 2026) |
| `batteries/due_diligence/` | Whether the passport owes the address of the due diligence report | Art. 47 and 48(1); the passport date by the same guidance |
| `chemicals/svhc/` | Whether a declared substance of very high concern is stated in full, and whether it is on the Candidate List | REACH Art. 33; the embedded list carries its own date |
| `chemicals/cas/` | Whether a CAS number is well formed and its check digit right | The CAS number format |
| `unsold_goods/` | Whether a product falls under the destruction ban, and what a yearly disclosure may state | ESPR Arts. 24 and 25 and Annex VII; Implementing Regulation (EU) 2026/2 |
| `lineage/` | Whether a link from a passport to its predecessors is backed by evidence | ESPR Art. 11(d); for batteries Art. 77(7) of Regulation (EU) 2023/1542 |
| `lint/` | Whether a value is implausible. Advice only: it never blocks a publish | No act |

---

## Summary

| Module | Status | Unblocked by |
|---|---|---|
| `batteries/chemistry/` | Implemented | |
| `batteries/recycled_content/` | Implemented, by placing date | |
| `batteries/degradation/` | Pending | Art. 10(5) delegated acts (due 18 Feb 2026 and 18 Feb 2027) |
| Battery CO₂e class | Pending (belongs in `dpp-calc`) | Art. 7(2) delegated act |
| `textiles/fibre/` | Implemented | |
| `textiles/care.rs` | Schema change needed | A structured `careSymbols` field in the textile schema |
| `batteries/passport_scope.rs`, `passport_content/`, `due_diligence/` | Implemented | |
| `chemicals/svhc/`, `chemicals/cas/`, `chemicals/surfactants/` | Implemented, as checks of the data | |
| `unsold_goods/`, `lineage/` | Implemented | |
| `electronics/spare_parts.rs` | Schema change needed | A period field in the electronics schema, and each act read |
| `metals/aluminium/` | Benchmarks only | A passport threshold in an ESPR delegated act (indicative adoption 2027) |
| `metals/steel.rs` | Pending | An ESPR delegated act (timeline unknown) |
| `construction/mod.rs` | Not mandated yet | A CPR 2024/3110 Art. 75(1) delegated act (none adopted; undated) |
| `toys/mod.rs` | Not mandated yet | The toy passport data requirements (passport from 1 August 2030) |
