//! What a battery passport must contain, by battery type and fact.

use super::super::battery_facts::BatteryFacts;
use super::super::battery_use::BatteryUse;
use super::super::due_diligence::{DueDiligenceScope, due_diligence_scope};

/// What a category owes for one data point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// The guidance marks it mandatory. A published passport without it is
    /// missing content the law requires.
    Mandatory,
    /// *"If applicable"*, *"where possible"*, or *"only applicable for some
    /// industrial batteries"* — the duty exists but its trigger is a fact about
    /// the individual battery that no schema can decide.
    Conditional,
    /// *"Not to be filled/displayed"*. Present in a passport of this category,
    /// the value is not merely surplus — the guidance says it does not belong.
    NotApplicable,
    /// The guidance does not cover this category, or does not name this field.
    /// Distinct from [`Self::NotApplicable`]: one is a recorded exclusion, the
    /// other is an absence of evidence.
    Unknown,
    /// The law takes this battery out of the duty, and the field is not barred.
    ///
    /// Distinct from [`Self::NotApplicable`], which says the field does not
    /// belong in a passport of this category at all. Here the duty exists for
    /// the category and this battery is excused from it, so a value supplied
    /// anyway is not wrong.
    Exempt,
    /// The battery is new, and the guidance lets a new battery leave the field without a value.
    ///
    /// Not an exemption: the value does not exist yet, and it is owed as soon as the battery is
    /// used. A caller says that it is not yet available, and never that the point is met.
    NotYetAvailable,
    /// The answer turns on a fact about this battery that the caller did not
    /// supply, and the variant names it.
    ///
    /// Distinct from [`Self::Unknown`]: that one says nobody has read the
    /// guidance against this field; this one says the rule is known and the
    /// input it needs is missing. **Not an exemption**, and a caller must not
    /// treat it as one.
    Undetermined(MissingFact),
}

impl Requirement {
    /// Whether a passport of this category may carry the field at all.
    #[must_use]
    pub const fn permits_presence(self) -> bool {
        !matches!(self, Self::NotApplicable)
    }
}

/// A fact a [`Requirement::Undetermined`] answer is waiting on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingFact {
    /// The date the battery was placed on the market or put into service.
    PlacingDate,
    /// The operator's declaration against Art. 47, first paragraph
    /// ([`OperatorScope`](super::super::due_diligence::OperatorScope)).
    OperatorScope,
    /// The status of the battery, which says whether it can be a new one
    /// ([`BatteryUse`]).
    Status,
}

impl MissingFact {
    /// The wire name of the product group-data field that supplies the fact.
    #[must_use]
    pub const fn field(self) -> &'static str {
        match self {
            Self::PlacingDate => "placedOnMarketDate",
            Self::OperatorScope => "dueDiligenceOperatorScope",
            Self::Status => "batteryStatus",
        }
    }
}

/// The category a rule is being asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Ev,
    Lmt,
    Industrial,
}

fn category_of(battery_type: &str) -> Option<Category> {
    let t = battery_type.trim();
    let eq = |s: &str| t.eq_ignore_ascii_case(s);
    if eq("ev") {
        Some(Category::Ev)
    } else if eq("lmt") {
        Some(Category::Lmt)
    } else if eq("industrial") {
        Some(Category::Industrial)
    } else {
        // portable, sli / starting-lighting-ignition, unknown — outside the
        // guidance's scope entirely.
        None
    }
}

use Requirement::{Conditional as C, Mandatory as M, NotApplicable as X};

/// One row per data point: the wire field name, then EV, LMT, industrial.
///
/// Numbered and ordered as version 5 of the Commission's guidance (23 December 2026)
/// numbers its data points, so the two can be read side by side. Fields the guidance marks
/// mandatory for all three are included rather than defaulted, because "we checked and it is uniform" and "we did not
/// check" must not look the same in this table.
const REQUIREMENTS: &[(&str, Requirement, Requirement, Requirement)] = &[
    // ── Art. 77(3) — the identifier the passport is reached by ─────────────
    // Guidance data point 1, "unique identifier", mandatory for all three —
    // and deliberately **not a row**. This table checks product-group data,
    // and the identifier is not there: it is the passport's data carrier
    // identifier, the product identifier together with the carrier serial the
    // operator attributes on the envelope, which is what the QR code links to.
    // A `batteryPassportNumber` field required here would be a second home for
    // one identifier, free to disagree with the one the label actually carries.
    // ── Annex VI Part A, reached by Annex XIII point 1(a) ──────────────────
    // Guidance data point 5, the manufacturer's web and email address, is *"Optional,
    // to be filled if such data is available"* for all three categories, and has **no
    // row**: this table has no `Optional` level, and a field with no row is owed by
    // no category. The addresses are `ManufacturerInfo::website` and `email` on the
    // passport's envelope, which this table does not read.
    //
    // Guidance data point 6, the battery category, Annex VI Part A point 2.
    ("batteryType", M, M, M),
    // Guidance data point 7: "model identification and batch or serial
    // number, or product number or another element allowing their
    // identification" ("at least one of"), the second half of Part A point 2.
    //
    // **Any one of three.** Art. 38(6) has the battery bear a model identification
    // with a batch or serial number, *"or product number or another element allowing
    // their identification"*, and the guidance row reads the same. The three keys
    // below are alternatives, listed in `ANY_ONE_OF`: each answers `Mandatory` by
    // name, and the point is met when any one is present and not blank. They are
    // therefore not in `mandatory_fields`, and `mandatory_alternatives` yields the
    // group instead. The batch or serial number the first alternative goes with is
    // on the passport's envelope, which this table does not read.
    ("batteryModelId", M, M, M),
    ("batteryProductNumber", M, M, M),
    ("batteryOtherIdentificationElement", M, M, M),
    // Guidance data point 8 — Part A point 3.
    ("manufacturingPlace", M, M, M),
    // Guidance data point 9 — Part A point 4, "month and year".
    ("manufacturingDate", M, M, M),
    ("batteryWeightKg", M, M, M),
    ("nominalCapacityAh", M, M, M),
    ("batteryChemistry", M, M, M),
    // Data point 13. The guidance lets it be left empty when no hazardous substance is present,
    // which a passport says with an empty list: see `EMPTY_SAYS_NONE`.
    ("hazardousSubstances", M, M, M),
    // Annex VI Part A point 9 is owed through `extinguishingAgent`, the text keyed by
    // language. The legacy `usableExtinguishingAgent` beside it keeps no row, which makes it
    // optional and never barred: it stays readable and may be stated.
    ("extinguishingAgent", M, M, M),
    // Data point 15, the materials of Regulation (EU) 2024/1252 above 0,1 % by weight. An empty
    // list says that the battery has none.
    ("criticalRawMaterials", M, M, M),
    // ── Annex XIII point 1 ─────────────────────────────────────────────────
    // Guidance data points 17 to 23 are *"not to be filled/displayed as of 18
    // February 2027"* for all three categories, each with its own reason:
    //
    // - Points 17 and 18, the carbon footprint: the format is still to be
    //   specified in the upcoming implementing act.
    // - Point 19, the due diligence report: *"as envisaged by Article 52(3),
    //   required from 18 August 2028"*. Version 2.0 said *"as provided in Article
    //   48(1), required from August 2027"*. Art. 48(1), as replaced by Reg. (EU)
    //   2025/1561, applies the due diligence obligations from 18 August 2027
    //   (`DUE_DILIGENCE_REQUIRED_FROM`). The data point is the information "as indicated
    //   in the report referred to in Article 52(3)" (Annex XIII point 1(d)), and that
    //   article, as replaced by Reg. (EU) 2026/2835, has the report public by 18 August
    //   2028, so the passport's date is that one (`DUE_DILIGENCE_PASSPORT_FROM`). This table records the obligation as of
    //   February 2027, so the row stays `NotApplicable`, and `due_diligence_url` answers for
    //   it instead: not to be filled before 18 August 2028, then owed unless Art. 47
    //   exempts the battery. It is not a plain `Mandatory` from that date, because
    //   Art. 47 takes two cases out of the chapter that the guidance does not
    //   mention. A battery placed between the two dates owes due diligence and is
    //   refused at first publish if it states the address.
    // - Points 20 to 23, the shares of cobalt, lithium, nickel and lead recovered
    //   from waste: *"to be applied as envisaged by Article 8"*. Version 1.0 had them
    //   `Mandatory` for all three.
    //
    // `NotApplicable` is the honest class for each. It is not a statement that the
    // field is wrong; it is the guidance saying a value filed today cannot be the one
    // that will be asked for.
    //
    // `co2ePerUnitKg` is not a guidance data point. It is barred beside point 17
    // because a per-unit figure labelled carbon footprint states a footprint
    // the guidance says not to display, in a unit that is not the one
    // Article 7(1)(d) sets for the declaration (per kWh of total energy over the
    // expected service life).
    //
    // Distinct from disclosure: `dueDiligenceUrl` is Annex XIII point 1(d) and
    // therefore *public* when it is eventually filled. What may be seen and
    // whether it may be filled are different axes, and this table only answers
    // the second.
    ("co2ePerUnitKg", X, X, X),
    ("carbonFootprintClass", X, X, X),
    // Data point 17, the carbon footprint declaration of Annex XIII point 1(c), is the
    // row `carbonFootprintDeclaration` answers: the footprint per kWh, the footprint
    // per life cycle stage, the declaration's number, the study link and the class per
    // plant of Art. 7(1)(d) to (g) and 7(2). Data point 18, the label, has no key of its own.
    // The label shows the per-kWh figure and the class, which the declaration holds, so
    // it is not stated twice. The legacy `carbonFootprintClass` keeps its row beside it.
    ("carbonFootprintDeclaration", X, X, X),
    ("dueDiligenceUrl", X, X, X),
    ("recycledContentCobaltPct", X, X, X),
    ("recycledContentLithiumPct", X, X, X),
    ("recycledContentNickelPct", X, X, X),
    ("recycledContentLeadPct", X, X, X),
    // Data point 24, point 1(f), is mandatory in every version.
    ("renewableContentPct", M, M, M),
    // Data point 25, the rated capacity of point 1(g), is *"not to be filled/displayed
    // - repetition, same data required under data point 11"* for every category, and
    // has **no row**, as data point 16 has none. The Ah figure a passport does carry is
    // Annex VI Part A point 6 (data point 11), `nominalCapacityAh`, above. A row here
    // named a top-level key that does not exist: the schema's top level is closed, and
    // `dynamicPerformance.ratedCapacityAh` is the measured figure of data point 51, a
    // different data point, so the row could never be reached. A field with no row is
    // `Unknown`, which bars nothing.
    ("minimalVoltageV", M, M, M),
    ("nominalVoltageV", M, M, M),
    ("maximumVoltageV", M, M, M),
    ("originalPowerCapabilityW", M, M, M),
    ("powerLimitMinW", M, M, M),
    ("powerLimitMaxW", M, M, M),
    // 1(j), data points 31 and 32: "only applicable for some industrial batteries
    // where lifetime can be expressed in cycles".
    // The reference test is owed through `cycleLifeReferenceTest`, the text keyed by language,
    // and the legacy `expectedLifetimeReferenceTest` keeps no row.
    ("expectedLifetimeCycles", M, M, C),
    ("cycleLifeReferenceTest", M, M, C),
    // 1(k), data point 33: mandatory for EV only, and explicitly not for the other two.
    ("capacityThresholdForExhaustionPct", M, X, X),
    // The test of the range is owed through `notInUseTemperatureRangeTest`, the text keyed by
    // language, and the legacy `notInUseTemperatureReferenceTest` keeps no row.
    ("notInUseTemperatureRange", M, M, M),
    ("notInUseTemperatureRangeTest", M, M, M),
    // 1(m), data point 35: "if applicable (if commercial warranty envisaged)".
    ("commercialWarrantyPeriodMonths", C, C, C),
    // 1(n), data points 36 and 37: "only applicable for some industrial batteries".
    ("initialRoundTripEfficiencyPct", M, M, C),
    ("roundTripEfficiencyAtHalfCycleLifePct", M, M, C),
    ("internalCellResistanceMohm", M, M, M),
    ("internalPackResistanceMohm", M, M, M),
    // 1(p), data point 39, the **charge** C-rate: mandatory for EV and LMT, and
    // "only applicable for some industrial batteries".
    ("cycleLifeTestCRate", M, M, C),
    // Data point 40, the **discharge** C-rate of the same test, is *"Optional"* for all
    // three categories and has **no row**: this table has no `Optional` level, and a
    // field with no row is owed by no category. `cycleLifeDischargeCRate` carries it.
    //
    // 1(q), data point 41: "the marking requirements laid down in Article 13(4)
    // [Yes/No]", mandatory for all three categories. The row is
    // `separateCollectionSymbolApplied`, the statement that the marking requirement is
    // met. This table asks only whether it is stated, and `NEVER_FALSE` holds that a no
    // is refused. `markingInformation`, the markings
    // as text, keeps no row and is never read as that statement.
    //
    // Point 1(q) reads "the marking requirements laid down in Article 13(4) and (5)" since
    // corrigendum C4 (consolidated text of 31 July 2025, p. 126), and data points 41 and 42 are
    // its two halves. The text as first published had "Article 13(3) and (4)".
    ("separateCollectionSymbolApplied", M, M, M),
    // 1(q), data point 42, Art. 13(5), "[code list]": "cadmium or lead symbol if
    // applicable", the same words for all three categories. `chemicalSymbols`
    // lists every symbol; the single `hazardSymbol` it supersedes has no row,
    // like the other superseded fields that stay readable.
    ("chemicalSymbols", C, C, C),
    // 1(r), data point 43, "[web link to the document and corresponding integrities]":
    // a list, because the declaration can be drawn up in several documents, and the
    // Commission's model has a list too. Each reference has its own `integrity`.
    ("euDeclarationsOfConformity", M, M, M),
    // Data point 45, the instructions for use of 1(t), is *"not to be filled/displayed
    // as of 18 February 2027"* while its application provisions are on hold pending the
    // Omnibus adoption, and has no field at all. Regulation (EU) 2026/2810, Annex V (OJ L,
    // 2026/2810, 29.12.2026), adds point 1(t), for stationary battery energy storage systems
    // only, and applies it from 13 July 2029.
    //
    // 1(s), data point 44: the ten Art. 74(1) items, each mandatory for every category. A row
    // names its member by a dotted path from the top of the data. The single
    // `wasteBatteryInformation` text they supersede has no row, and is never
    // read as any one of them.
    (
        "wasteBatteryManagement.endUserRoleInWastePrevention",
        M,
        M,
        M,
    ),
    (
        "wasteBatteryManagement.endUserRoleInSeparateCollection",
        M,
        M,
        M,
    ),
    ("wasteBatteryManagement.separateCollectionPoints", M, M, M),
    ("wasteBatteryManagement.takeBackCollectionPoints", M, M, M),
    (
        "wasteBatteryManagement.preparationForReuseFacilities",
        M,
        M,
        M,
    ),
    (
        "wasteBatteryManagement.preparationForRepurposingFacilities",
        M,
        M,
        M,
    ),
    (
        "wasteBatteryManagement.wasteBatteryTreatmentFacilities",
        M,
        M,
        M,
    ),
    (
        "wasteBatteryManagement.wasteBatterySafetyInstructions",
        M,
        M,
        M,
    ),
    ("wasteBatteryManagement.batteryLabelSymbolMeaning", M, M, M),
    ("wasteBatteryManagement.batterySubstancesImpact", M, M, M),
    // ── Annex XIII points 2 and 3 ──────────────────────────────────────────
    // Each point is owed once, through the key that states the format the guidance
    // gives it. A key that stands beside it for the same point loses its row, which
    // makes it optional and never barred: it stays readable and may be stated.
    //
    // 2(a), data point 46, "[free text]": the detailed composition, including the
    // materials of the cathode, anode and electrolyte, as one text. The structured
    // `cathodeMaterial`, `anodeMaterial` and `electrolyteMaterial` carry the active
    // materials by weight, and keep no row.
    ("detailedComposition", M, M, M),
    // 2(b), data point 47, "[web link(s) to the document(s) and corresponding
    // integrities]": the part numbers for components and the contact details of sources
    // for replacement spares are **one** data point, given as links. `sparePartsDocument`,
    // a list of references, carries it, and `componentPartNumbers` and `sparePartsContacts`
    // keep no row. Any one reference satisfies it.
    ("sparePartsDocument", M, M, M),
    // 2(c), data point 48. The typed references supersede the bare `disassemblyInstructionsUrl`.
    ("dismantlingInformationDocument", M, M, M),
    // 2(d), data point 49, and 3, data point 50. The typed references supersede the texts
    // `safetyMeasures` and `testReportResults`, which have no row.
    ("safetyMeasuresDocument", M, M, M),
    ("testReportDocument", M, M, M),
    // ── Annex XIII point 4 — the individual-battery tier ───────────────────
    // 4(a), data points 51 to 60, the ten figures of `DynamicPerformance`: mandatory for EV
    // and LMT. For industrial batteries version 2.0 said "if applicable", and since version 4
    // it says "only for rechargeable batteries" (data points 52 to 56 and 60), "same as data
    // point 11 (capacity); only for rechargeable batteries" (51), "only for rechargeable
    // batteries, if applicable" (57 and 58) and "only for rechargeable batteries and
    // except for non-cycle applications" (59). Each is a fact about the individual
    // battery that no schema can decide, so the level is the same, `Conditional`.
    // Data points 57 and 58 are "if applicable" for EV and LMT too.
    //
    // **One row each, as for the waste items.** A row for the block was met by a block with
    // one figure, or with none. For EV and LMT data point 51 reads "same as data point 11
    // (capacity)", which is mandatory; it is the measured figure, and not a repetition that
    // is not to be filled, as data point 25 is.
    ("dynamicPerformance.ratedCapacityAh", M, M, C),
    ("dynamicPerformance.capacityFadePct", M, M, C),
    ("dynamicPerformance.powerW", M, M, C),
    ("dynamicPerformance.powerFadePct", M, M, C),
    ("dynamicPerformance.internalResistanceMohm", M, M, C),
    ("dynamicPerformance.internalResistanceIncreasePct", M, M, C),
    ("dynamicPerformance.roundTripEfficiencyPct", C, C, C),
    ("dynamicPerformance.roundTripEfficiencyFadePct", C, C, C),
    ("dynamicPerformance.expectedLifetimeCycles", M, M, C),
    ("dynamicPerformance.expectedLifetimeYears", M, M, C),
    // 4(b), data points 61 to 66: the two disjoint state-of-health lists of Annex VII Part A. One
    // row each, as for the measured figures: a row for the block was met by a block with nothing
    // in it. Which list applies is `degradation::annex_vii_parameter_set_for`, and the guidance
    // marks the other one *"not to be filled/displayed"*.
    //
    // **Data points 62 to 66 are owed for every LMT battery.** Version 5 says *"mandatory if the
    // battery has a management system"*, and Art. 14(1) has these parameters in the battery
    // management system of every LMT battery. For industrial batteries they are *"mandatory only
    // for stationary battery energy storage systems and if they have a battery management
    // system"*, which this table does not see, so the level is `Conditional`.
    //
    // Data points 63, 64 and 66 are *"where possible"* in Annex VII too, so they are
    // `Conditional`. Version 5 says the same of 65, the evolution of the self-discharge, and the
    // annex does not, so that one is owed.
    //
    // A new battery leaves all of them without a value: see `awaits_use`.
    ("stateOfHealth.socePct", M, X, X),
    // 62, by either of the two keys: the share of the rated capacity, or the capacity in Ah.
    ("stateOfHealth.remainingCapacityPct", X, M, C),
    ("stateOfHealth.remainingCapacityAh", X, M, C),
    ("stateOfHealth.remainingPowerCapabilityPct", X, C, C),
    ("stateOfHealth.remainingPowerCapabilityW", X, C, C),
    ("stateOfHealth.remainingRoundTripEfficiencyPct", X, C, C),
    // 65, by either of the two keys: the current rate, or the dated ones.
    ("stateOfHealth.selfDischargeRatePctPerMonth", X, M, C),
    ("stateOfHealth.selfDischargeRateSeries", X, M, C),
    ("stateOfHealth.ohmicResistanceMohm", X, C, C),
    // **`expectedLifetime` has no row, and that is deliberate.** Annex XIII point 4(b)
    // asks only for "information on the state of health of the battery pursuant to
    // Article 14", and the guidance's state-of-health data points cover the parameters
    // of Annex VII Part A only. Annex VII Part B, the expected lifetime parameters of
    // stationary and LMT batteries (the dates of manufacture and of putting into
    // service, energy and capacity throughput, harmful events, and full equivalent
    // cycles), is a duty Article 14(1) places on the battery management system, not a
    // passport data point: no data point of the guidance carries it. Part B items the
    // guidance does carry elsewhere keep their own rows (the date of manufacture, the
    // charge and discharge cycles, the negative events). The field stays optional, so a
    // passport may state it. The CIRPASS-2 data set, whose basis predates the guidance,
    // asks for the Part B items for LMT batteries, which is a difference between the two
    // sources and not a gap in this table. Do not add a row on the strength of it.
    // Source: guidance version 5, data points 61 to 66 under Annex XIII point 4(b).
    //
    // 4(c), data point 67: the status of the battery, mandatory for all three.
    ("batteryStatus", M, M, M),
    // 4(d), data points 68 to 71: "mandatory as soon as the battery starts to be used", for every
    // category. Whether it has is `BatteryUse`, and a new battery leaves them without a value: see
    // `awaits_use`.
    //
    // 68, "the number of charging and discharging cycles", one number as the Commission's model has
    // it. The two separate counts keep no row.
    ("usageHistory.chargeDischargeCycles", M, M, M),
    // 69, as one text by language. The legacy list `negativeEvents` keeps no row. A battery with no
    // such event says so in the text.
    ("usageHistory.negativeEventsDescription", M, M, M),
    // 70 and 71, "periodically recorded information", each by the histogram the guidance names or
    // by the dated readings, which the annex's words fit as well.
    ("usageHistory.temperatureHistogram", M, M, M),
    ("usageHistory.operatingConditions", M, M, M),
    ("usageHistory.stateOfChargeHistogram", M, M, M),
    ("usageHistory.stateOfCharge", M, M, M),
];

/// Groups of fields of which **any one** meets the point they share.
///
/// Every member has a row of its own, so the answer by name is still its category's. What
/// changes is the question *"which fields must a passport carry"*: a member is not owed by
/// itself, and the group is owed once, met by a member that is present and not blank. A
/// group is owed for a category when each of its members is mandatory there.
const ANY_ONE_OF: &[&[&str]] = &[
    &[
        "batteryModelId",
        "batteryProductNumber",
        "batteryOtherIdentificationElement",
    ],
    &[
        "stateOfHealth.remainingCapacityPct",
        "stateOfHealth.remainingCapacityAh",
    ],
    &[
        "stateOfHealth.selfDischargeRatePctPerMonth",
        "stateOfHealth.selfDischargeRateSeries",
    ],
    &[
        "usageHistory.temperatureHistogram",
        "usageHistory.operatingConditions",
    ],
    &[
        "usageHistory.stateOfChargeHistogram",
        "usageHistory.stateOfCharge",
    ],
];

/// The lists that say *"none"* when they are empty: a battery without a hazardous substance or
/// without a critical raw material. Any other empty list states nothing, and is absent.
pub const EMPTY_SAYS_NONE: &[&str] = &["hazardousSubstances", "criticalRawMaterials"];

/// Whether the guidance lets a new battery leave `field` without a value: data points 61 to 66 and
/// 68 to 71, by the footnotes 6 to 15 of version 5.
///
/// Where such a field is mandatory, it is owed once the battery is used. The figures of data points
/// 51 to 60 have no such footnote, so a new battery owes them.
#[must_use]
pub fn awaits_use(field: &str) -> bool {
    field.starts_with("stateOfHealth.") || field.starts_with("usageHistory.")
}

/// The answer for `field` with the facts of this battery, where the table says `row`.
///
/// Two kinds of row need them: those a new battery can leave without a value ([`awaits_use`]), and
/// guidance data point 19, `dueDiligenceUrl`.
fn with_facts(field: &str, row: Requirement, facts: BatteryFacts) -> Requirement {
    if field == "dueDiligenceUrl" {
        return due_diligence_url(facts);
    }
    if row != Requirement::Mandatory || !awaits_use(field) {
        return row;
    }
    match facts.battery_use {
        BatteryUse::New => Requirement::NotYetAvailable,
        BatteryUse::Used => row,
        BatteryUse::NotStated => Requirement::Undetermined(MissingFact::Status),
    }
}

/// Guidance data point 19, for all three categories.
/// The answer is the same for each because Art. 48(1) names "batteries" without
/// distinguishing them, and the guidance gives one date for all three.
fn due_diligence_url(facts: BatteryFacts) -> Requirement {
    let scope = due_diligence_scope(
        facts.placed_on_market,
        facts.second_life,
        facts.operator_scope,
    );
    match scope {
        DueDiligenceScope::Required => Requirement::Mandatory,
        DueDiligenceScope::NotYetBinding => Requirement::NotApplicable,
        DueDiligenceScope::ExemptSecondLife | DueDiligenceScope::ExemptBelowTurnoverThreshold => {
            Requirement::Exempt
        }
        DueDiligenceScope::PlacingDateUnknown => {
            Requirement::Undetermined(MissingFact::PlacingDate)
        }
        DueDiligenceScope::OperatorScopeUndeclared => {
            Requirement::Undetermined(MissingFact::OperatorScope)
        }
    }
}

/// What a battery of `battery_type` owes for the passport field `field`.
///
/// `field` is the **wire** name — `expectedLifetimeCycles`, not
/// `expected_lifetime_cycles`. A member of an object is named by its dotted path
/// from the top of the data, `wasteBatteryManagement.separateCollectionPoints`,
/// where the block's members are owed one by one. It is the wire name because this crate is `no_std` and zero-dep and
/// is consumed both by the domain types and by the Wasm product group plugins, which
/// see JSON and never the Rust struct.
///
/// `facts` is read only by a row whose answer turns on one (see the module
/// documentation); every other row ignores it, so a caller with no facts to give
/// passes [`BatteryFacts::default()`] and loses nothing but those rows' answers.
///
/// Returns [`Requirement::Unknown`] for a category the guidance does not cover
/// (portable, SLI) and for a field it does not name. A caller must not read
/// that as permission or as prohibition — it means nobody has checked.
#[must_use]
pub fn annex_xiii_requirement(field: &str, battery_type: &str, facts: BatteryFacts) -> Requirement {
    let Some(category) = category_of(battery_type) else {
        return Requirement::Unknown;
    };
    let mut i = 0;
    while i < REQUIREMENTS.len() {
        let (name, ev, lmt, ind) = REQUIREMENTS[i];
        if name.as_bytes() == field.as_bytes() {
            let row = match category {
                Category::Ev => ev,
                Category::Lmt => lmt,
                Category::Industrial => ind,
            };
            return with_facts(name, row, facts);
        }
        i += 1;
    }
    Requirement::Unknown
}

/// Every row's answer for this category, in table order. Empty for a category
/// the guidance does not cover.
fn requirements(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = (&'static str, Requirement)> {
    let category = category_of(battery_type);
    REQUIREMENTS.iter().filter_map(move |(name, ev, lmt, ind)| {
        let table = match category? {
            Category::Ev => *ev,
            Category::Lmt => *lmt,
            Category::Industrial => *ind,
        };
        Some((*name, with_facts(name, table, facts)))
    })
}

/// Every field this category must carry, in table order. A name may be a dotted
/// path to a member of an object (see [`annex_xiii_requirement`]), which a caller
/// reads by walking the path.
///
/// The publish gate's input. Iterating the table rather than exposing it keeps
/// the rows private, so a caller cannot come to depend on their order or arity.
///
/// A field that is one of several alternatives is **not** listed here, because it is not
/// owed by itself: see [`mandatory_alternatives`].
pub fn mandatory_fields(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static str> {
    fields_at(Requirement::Mandatory, battery_type, facts)
}

fn fields_at(
    answer: Requirement,
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static str> {
    requirements(battery_type, facts).filter_map(move |(name, r)| {
        let alternative = ANY_ONE_OF.iter().any(|group| group.contains(&name));
        (r == answer && !alternative).then_some(name)
    })
}

/// Every field a new battery leaves without a value for now, in table order.
///
/// A caller that reports on a passport names the absent ones as not yet available. The publish gate
/// does not refuse for them. [`not_yet_available_alternatives`] has the points that several fields
/// can meet.
pub fn not_yet_available_fields(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static str> {
    fields_at(Requirement::NotYetAvailable, battery_type, facts)
}

/// Every group of fields this category owes **one of**, in table order. The point a group
/// stands for is met when any one member is present and not blank, where blank text and
/// `null` count as absent, as for [`mandatory_fields`].
///
/// The other half of the publish gate's input. A caller checks each group and names every
/// member when none is stated.
pub fn mandatory_alternatives(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static [&'static str]> {
    alternatives_at(Requirement::Mandatory, battery_type, facts)
}

fn alternatives_at(
    answer: Requirement,
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static [&'static str]> {
    ANY_ONE_OF.iter().copied().filter(move |group| {
        let mut members = group.iter();
        members.all(|field| annex_xiii_requirement(field, battery_type, facts) == answer)
    })
}

/// The groups of [`mandatory_alternatives`] that a new battery leaves without a value for now.
pub fn not_yet_available_alternatives(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'static [&'static str]> {
    alternatives_at(Requirement::NotYetAvailable, battery_type, facts)
}

/// The yes-or-no statements that a publishable passport cannot answer with no, because no battery is
/// exempt from what they are about. A no states that the law is not met.
///
/// `separateCollectionSymbolApplied` is the marking requirement of Art. 13(4), which is met on the
/// battery or, where the article allows it, on its packaging and the documents that come with it.
pub const NEVER_FALSE: &[&str] = &["separateCollectionSymbolApplied"];

/// Every field whose answer is [`Requirement::Undetermined`], with the fact it
/// is waiting on, in table order.
///
/// The publish gate refuses on these as well as on missing content: a field
/// whose obligation cannot be decided has not been shown to be optional.
pub fn undetermined_fields(
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = (&'static str, MissingFact)> {
    requirements(battery_type, facts).filter_map(|(name, r)| match r {
        Requirement::Undetermined(fact) => Some((name, fact)),
        _ => None,
    })
}

/// Every field of `present` that this category must not carry.
///
/// The complement of the usual question. A passport asserting a capacity
/// threshold for exhaustion on an LMT battery is not missing anything — it is
/// carrying content the guidance says does not belong, which a
/// mandatory-fields check would never notice.
pub fn fields_not_applicable<'a>(
    present: &'a [&'a str],
    battery_type: &str,
    facts: BatteryFacts,
) -> impl Iterator<Item = &'a str> {
    present.iter().copied().filter(move |f| {
        annex_xiii_requirement(f, battery_type, facts) == Requirement::NotApplicable
    })
}
