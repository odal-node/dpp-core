//! [`BatteryData`] — the Regulation (EU) 2023/1542 Annex XIII payload.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use super::super::common::CriticalRawMaterial;
use super::as_written::AsWritten;
use super::carbon_footprint_declaration::CarbonFootprintDeclaration;
use super::chemical_symbols::ChemicalSymbols;
use super::dynamic_performance::DynamicPerformance;
use super::expected_lifetime::ExpectedLifetime;
use super::hazardous_substance::{HazardSymbol, HazardousSubstance};
use super::material_composition::MaterialComposition;
use super::operator_scope::DueDiligenceOperatorScope;
use super::self_discharge_rate::SelfDischargeRate;
use super::state_of_health::StateOfHealth;
use super::temperature_range::TemperatureRange;
use super::usage_history::UsageHistory;
use super::waste_battery_management::WasteBatteryManagement;
use crate::document::{DocumentList, DocumentReference};
use crate::identifier::ProductIdentifier;
use crate::localized_text::LocalizedText;
use crate::product_group::{BatteryChemistries, BatteryStatus, BatteryType, CarbonFootprintClass};

/// Battery-specific fields required by the EU Battery Regulation 2023/1542.
///
/// All `Option` fields are optional under the regulation; non-`Option` fields
/// are mandatory for publishing a battery DPP. Fields added in v2.0.0 of the
/// schema are marked `Option` and `skip_serializing_if` to maintain backward
/// compatibility with v1.0.0 data.
///
/// # Superseded fields are kept, not deleted
///
/// The standing rule for this crate, and the reason `state_of_health_pct`,
/// `round_trip_efficiency_pct` and `internal_resistance_mohm` are all still
/// here:
///
/// > **A superseded field is marked legacy and retained. A field is deleted
/// > only when keeping it is itself the defect.**
///
/// Retention is the default because a stored record is entitled to keep its
/// value under the name it was written with. Re-homing it into a successor
/// asserts a correspondence the source never made — `internal_resistance_mohm`
/// cannot say whether it held the cell or the pack figure, so any lens that
/// picked one would invent the distinction the split exists to record. A legacy
/// field costs a doc comment and a `skip_serializing_if`; a wrong migration
/// costs the meaning of the data.
///
/// Deletion is reserved for the cases where the field's continued existence is
/// the harm rather than its obsolescence — `BatteryType::Other` silently
/// discarded unrecognised categories on round-trip, and the withdrawn IDTA and
/// ECLASS identifiers asserted another organisation's authority falsely. In
/// both, keeping the thing was the defect.
///
/// Legacy is marked by doc comment rather than `#[deprecated]`: the attribute
/// fires on every struct-literal construction, including every fixture, which
/// buys warning noise rather than safety in a struct nobody builds by accident.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryData {
    // ── v1.0.0 mandatory fields ──────────────────────────────────────────
    /// The unique product identifier for the battery model, in whichever EN 18219
    /// clause 5 scheme issued it — a 14-digit GTIN under scheme 1.
    pub product_identifier: ProductIdentifier,
    /// The chemistry of the battery — Annex VI Part A point 7: one, or several for a pack that
    /// mixes cells.
    pub battery_chemistry: BatteryChemistries,
    /// Nominal voltage in volts.
    pub nominal_voltage_v: f64,
    /// Capacity, in ampere-hours. **Annex VI Part A point 6** — "the capacity",
    /// mandatory for every battery category.
    ///
    /// Deliberately *not* Annex XIII point 1(g), "rated capacity (in Ah)",
    /// which the Commission's data-point guidance marks "not to be
    /// filled/displayed" for all three categories. The two are easy to
    /// conflate because this field is named for the second and required like
    /// the first. A third reading of the same quantity exists as a *measured*
    /// value in [`DynamicPerformance::rated_capacity_ah`]; that one is per
    /// battery, this one is per model.
    pub nominal_capacity_ah: f64,
    /// Expected lifetime in full charge–discharge cycles, as **declared for the
    /// model** — Annex XIII point 1(j).
    ///
    /// Optional because the duty is not universal: the obligation covers EV and
    /// LMT batteries but reaches industrial batteries only *"where lifetime can
    /// be expressed in cycles"*, and point 4(a) repeats the carve-out as
    /// *"except for non-cycle applications"*. A required field made an
    /// industrial battery with no meaningful cycle figure unrepresentable, so
    /// the constraint moves to a category-conditional rule rather than the
    /// schema. The *measured* counterpart is
    /// [`DynamicPerformance::expected_lifetime_cycles`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_lifetime_cycles: Option<u32>,
    /// Carbon footprint in kg CO₂e per battery unit (manufacturer-supplied or calculated).
    ///
    /// Optional from schema v2.8.0. It is **not** the carbon footprint
    /// declaration of Annex XIII point 1(c): Art. 7(1)(d) of Regulation (EU)
    /// 2023/1542 expresses that per kWh of the total energy the battery provides
    /// over its expected service life, and the Commission's battery passport
    /// guidance (v2.0, 15 August 2026) has it not filled or displayed as of
    /// February 2027 until an implementing act sets its format. A record written
    /// before v2.8.0 keeps the value it carries; `#[serde(default)]` reads one
    /// without it as `None`.
    ///
    /// ✅ COMPLIANCE-PIN: EU 2023/1542, Art. 7(1)(d), read in the consolidated
    /// text of 31.7.2025 on 2026-10-05; the one later amendment, Reg. (EU)
    /// 2026/1738, replaces Annex I only. The deferral is rows 17 and 18 of the
    /// Commission's *Digital Batteries Passport — data points by category*,
    /// v2.0 (15.8.2026).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub co2e_per_unit_kg: Option<f64>,

    // ── v1.0.0 optional fields ───────────────────────────────────────────
    /// Recycled cobalt content as a percentage of total cobalt (0.0–100.0).
    pub recycled_content_cobalt_pct: Option<f64>,
    /// Recycled lithium content as a percentage of total lithium (0.0–100.0).
    pub recycled_content_lithium_pct: Option<f64>,
    /// Recycled nickel content as a percentage of total nickel (0.0–100.0).
    pub recycled_content_nickel_pct: Option<f64>,
    /// **Legacy.** Current state of health as a percentage of original rated capacity.
    ///
    /// **Narrower than Annex VII Part A** — that annex defines state of health
    /// as state of certified energy for EV batteries and a five-parameter list
    /// for stationary storage and LMT, neither of which a single percentage can
    /// represent. New passports populate [`state_of_health`](Self::state_of_health).
    ///
    /// `Some(None)` is an explicit `null`. Before v3.0.0 a battery without the figure was
    /// written with one, and a signature covers it, so it is written back. v3.0.0 has no such
    /// key, and a new passport leaves this `None`, which writes nothing.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "stated_even_as_null"
    )]
    pub state_of_health_pct: Option<Option<f64>>,
    /// Rated energy in kilowatt-hours (distinct from capacity in Ah).
    pub rated_capacity_kwh: Option<f64>,

    // ── v2.0.0 — Annex XIII compliance fields (Battery Reg. 2023/1542) ──
    /// **Legacy.** Carbon footprint performance class label per Battery Regulation
    /// Art. 7(2), verbatim from the delegated act that established the scale.
    ///
    /// Held once for the model. Art. 7(2) has the class per model *per
    /// manufacturing plant*, which is what
    /// [`CarbonFootprintDeclaration::performance_class`] holds beside the plant's
    /// identifier. This key and its two ruleset keys stay readable, as a record
    /// written before the declaration keeps its value under its own name.
    ///
    /// Meaningless without the two provenance fields below: the same label
    /// denotes different thresholds under different revisions of the scale, and
    /// Art. 7(2) requires those thresholds to be reviewed every three years.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon_footprint_class: Option<CarbonFootprintClass>,

    /// Identifier of the ruleset whose class boundaries produced
    /// `carbon_footprint_class`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon_footprint_class_ruleset_id: Option<String>,

    /// Version of the ruleset identified by `carbon_footprint_class_ruleset_id`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon_footprint_class_ruleset_version: Option<String>,

    /// URL to supply chain due diligence documentation (Art. 47–52).
    /// Must link to a publicly accessible policy describing the due
    /// diligence process for raw material sourcing.
    ///
    /// Not to be filled for a battery placed on the market before 18 August 2028:
    /// data point 19 of version 4 of the Commission's guidance has the passport carry
    /// the information of the report of Art. 52(3) from that date, and the content
    /// gate refuses it earlier. The due diligence obligations themselves apply from
    /// 18 August 2027 (Art. 48(1)).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_diligence_url: Option<String>,

    /// Cathode active material composition.
    ///
    /// Optional detail beside [`detailed_composition`](Self::detailed_composition),
    /// which carries Annex XIII point 2(a) as the guidance gives it, as free text. It
    /// has no row in the content table, and stays readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cathode_material: Option<Vec<MaterialComposition>>,

    /// Anode active material composition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anode_material: Option<Vec<MaterialComposition>>,

    /// Electrolyte composition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub electrolyte_material: Option<Vec<MaterialComposition>>,

    /// Critical raw materials present (Art. 5(2)) — list of CAS or EC numbers.
    /// The EU Critical Raw Materials Act (2024/1252) defines the canonical list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub critical_raw_materials: Option<Vec<CriticalRawMaterial>>,

    /// **Legacy.** URL or text for disassembly / dismantling instructions
    /// (Annex XIII §6).
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value
    /// under its own name, and so a build that knows only this key still reads a
    /// passport that carries it. New passports populate
    /// [`dismantling_information_document`](Self::dismantling_information_document),
    /// which states the media type of the document beside its link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disassembly_instructions_url: Option<String>,

    /// State-of-health determination methodology identifier, e.g.
    /// `"IEC 62660-1:2018"` or `"proprietary:vendor-model-v3"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soh_methodology: Option<String>,

    /// Minimum operating temperature in °C.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operating_temp_min_c: Option<f64>,

    /// Maximum operating temperature in °C.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operating_temp_max_c: Option<f64>,

    /// Rated energy in watt-hours (Wh). Required by Annex XIII separately
    /// from `rated_capacity_kwh`. For cells this is the Wh stamping value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rated_energy_wh: Option<f64>,

    /// Recycled lead content as a percentage (for lead-acid batteries).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycled_content_lead_pct: Option<f64>,

    /// Weight of the battery in kilograms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_weight_kg: Option<f64>,

    /// Battery category per EU Battery Regulation 2023/1542 Art. 1(3).
    ///
    /// **Required since v2.5.0.** Annex VI Part A point 2, made public by
    /// Annex XIII point 1(a), lists "the battery category" as mandatory
    /// content of the publicly accessible tier — so a battery passport
    /// without one omits content the law requires. Earlier schema versions
    /// carry no equivalent field, which is why the v2.4.0 → v2.5.0 lens
    /// refuses rather than upgrading a record that predates the mandate.
    pub battery_type: BatteryType,

    /// Round trip energy efficiency when new, as a percentage — **Annex XIII
    /// point 1(n)**, the first of the two figures that point requires.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_round_trip_efficiency_pct: Option<f64>,

    /// Round trip energy efficiency *"at 50 % of cycle-life"*, as a percentage
    /// — **Annex XIII point 1(n)**, the second figure.
    ///
    /// The 50% is of **cycle-life**, not of state of charge. This field was
    /// previously named `round_trip_efficiency_pct` and documented as "at 50%
    /// state of charge", which names no data point in the regulation: 1(n) has
    /// no state-of-charge qualifier, and the only other round-trip efficiency
    /// in the annex is the measured one at point 4(a). Renamed so the condition
    /// travels with the field rather than in a comment that was wrong.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round_trip_efficiency_at_half_cycle_life_pct: Option<f64>,

    /// **Legacy.** Round trip energy efficiency, unqualified — the single field
    /// that preceded the Annex XIII point 1(n) pair above.
    ///
    /// Retained so a record written against v2.5.0 keeps its value under its own
    /// name rather than being reinterpreted or refused. Its doc comment then
    /// read "at 50% state of charge", a condition 1(n) does not state, so the
    /// number's exact meaning is whatever the filer intended. New passports
    /// populate [`initial_round_trip_efficiency_pct`](Self::initial_round_trip_efficiency_pct)
    /// or
    /// [`round_trip_efficiency_at_half_cycle_life_pct`](Self::round_trip_efficiency_at_half_cycle_life_pct).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub round_trip_efficiency_pct: Option<f64>,

    /// **Legacy.** Internal resistance in milliohms, without saying whether it
    /// is the cell or the pack figure Annex XIII point 1(o) requires.
    ///
    /// That ambiguity is the reason the field was split, and the reason this one
    /// is kept rather than migrated: no rule can decide which measurement a
    /// stored value was, and inventing one would manufacture the distinction.
    /// Preserved verbatim; new passports populate
    /// [`internal_cell_resistance_mohm`](Self::internal_cell_resistance_mohm)
    /// and [`internal_pack_resistance_mohm`](Self::internal_pack_resistance_mohm).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_resistance_mohm: Option<f64>,

    /// Internal **cell** resistance in milliohms (mΩ) — **Annex XIII point
    /// 1(o)**, *"internal battery cell and pack resistance"*.
    ///
    /// Two measurements, not one. The single `internal_resistance_mohm` this
    /// replaces could not say which it held, and carried an invented "at 50%
    /// SoC" qualifier that 1(o) does not state. The *measured* per-battery
    /// resistance is a different data point and lives at
    /// [`DynamicPerformance::internal_resistance_mohm`], which the annex does
    /// state as a single value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_cell_resistance_mohm: Option<f64>,

    /// Internal **pack** resistance in milliohms (mΩ) — Annex XIII point 1(o),
    /// the other half of the same requirement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub internal_pack_resistance_mohm: Option<f64>,

    // ── v2.1.0 ───────────────────────────────────────────────────────────
    /// Date the battery was placed on the EU market or put into service.
    ///
    /// Staged obligations attach by this date, never by the date of
    /// assessment: Art. 8(2) recycled-content minimums bind batteries placed
    /// on the market from 18 Aug 2031, and Art. 8(3) from 18 Aug 2036. Without
    /// it, no phase determination is possible and none should be assumed.
    ///
    /// **The second-life carve-outs are not a grandfather clause**, and this
    /// doc said they were until 2026-08-27. Art. 8(4) and Art. 10(4) reach only
    /// batteries prepared for re-use, prepared for repurposing, repurposed or
    /// remanufactured. A battery merely placed on the market early is not
    /// *exempted* by either — it is simply not yet caught by the paragraph that
    /// binds from a later date, which is a different mechanism and a different
    /// answer to give an operator. `batteryStatus` is what distinguishes them.
    ///
    /// The two carve-outs also differ from each other: Art. 8(4) asks for prior
    /// placement relative to the *operation*, Art. 10(4) relative to the
    /// *obligation dates*.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placed_on_market_date: Option<NaiveDate>,

    // ── v2.0.0 — Annex XIII identity & origin fields (Battery Reg. 2023/1542) ─
    /// Date and time of manufacture (Annex XIII §2 — "date of manufacture").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturing_date: Option<DateTime<Utc>>,

    /// Plant / location of manufacture (ISO 3166-1 alpha-2 country code or
    /// "ISO country:city" free-text per Annex XIII §2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturing_place: Option<String>,

    /// Manufacturer's battery model identifier as it appears on the physical label
    /// or accompanying technical documentation (Annex XIII §1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_model_id: Option<String>,

    /// **Superseded.** The unique identifier Art. 77(3) of Regulation (EU)
    /// 2023/1542 has the operator attribute is, from schema v2.7.0, the passport's
    /// data carrier identifier: the `productIdentifier` with the carrier serial the
    /// operator attributes on the passport itself. A second field holding the same
    /// identifier could only disagree with it. Retained so that a stored record
    /// keeps the value it was written with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_passport_number: Option<String>,

    // ── v2.4.0 — Annex VII Part B expected lifetime ─────────────────────
    /// Measured expected-lifetime parameters per Annex VII Part B.
    ///
    /// Stationary storage and LMT only — Part B does not reach EV batteries.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_lifetime: Option<Box<ExpectedLifetime>>,

    // ── v2.3.0 — Art. 8(1) declaration provenance ───────────────────────
    /// Calendar year the recycled-content shares pertain to.
    ///
    /// Art. 8(1) requires the shares "for each battery model **per year and per
    /// manufacturing plant**", so a percentage without both anchors is not the
    /// Art. 8(1) declaration — it is an unattributed number. The plant is
    /// `manufacturing_place`; this is the year.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recycled_content_reporting_year: Option<u16>,

    // ── v2.2.0 — Annex VII Part A state of health ────────────────────────
    /// State-of-health parameters per Annex VII Part A, in the parameter set
    /// its battery category requires. Supersedes `state_of_health_pct`.
    ///
    /// Boxed: the two Annex VII measurement blocks are large relative to the
    /// rest of `BatteryData` and populated only for batteries that actually
    /// report them, so `ProductGroupData` should not carry their weight inline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state_of_health: Option<Box<StateOfHealth>>,

    // ── v2.6.0 — Annex VI Part A and Annex XIII point 1, public tier ────────
    /// Hazardous substances **other than** mercury, cadmium or lead — Annex VI
    /// Part A point 8. Those three are restriction thresholds in `dpp_rules`,
    /// not declared content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hazardous_substances: Option<Vec<HazardousSubstance>>,

    /// **Legacy.** Extinguishing agent usable on this battery, for Annex VI Part A point 9,
    /// as plain text with no language.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value, and so a
    /// build that knows only this key still reads a passport that carries it. It is never
    /// given a language and the Commission's projection leaves it out. New passports
    /// populate [`extinguishing_agent`](Self::extinguishing_agent), which keys the text by
    /// language. It carries no row in the content table, so it is optional and never
    /// barred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usable_extinguishing_agent: Option<String>,

    /// Share of renewable content, as a percentage — Annex XIII point 1(f).
    /// Distinct from recycled content, which point 1(e) covers separately.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renewable_content_pct: Option<f64>,

    /// Minimal voltage in volts — Annex XIII point 1(h).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimal_voltage_v: Option<f64>,

    /// Maximum voltage in volts — Annex XIII point 1(h).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum_voltage_v: Option<f64>,

    /// The temperature range point 1(h) attaches to the voltage figures
    /// *"when relevant"*, **shared** by the three of them.
    ///
    /// A voltage that states a range of its own,
    /// [`minimal_voltage_temperature_range`](Self::minimal_voltage_temperature_range),
    /// [`nominal_voltage_temperature_range`](Self::nominal_voltage_temperature_range) or
    /// [`maximum_voltage_temperature_range`](Self::maximum_voltage_temperature_range),
    /// is read at that one, and this one stands for each voltage that states none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voltage_temperature_range: Option<TemperatureRange>,

    /// Original power capability in watts — Annex XIII point 1(i).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_power_capability_w: Option<f64>,

    /// Lower power limit in watts — Annex XIII point 1(i).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_limit_min_w: Option<f64>,

    /// Upper power limit in watts — Annex XIII point 1(i).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_limit_max_w: Option<f64>,

    /// The temperature range point 1(i) attaches to the power limits
    /// *"when relevant"*.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_temperature_range: Option<TemperatureRange>,

    /// **Legacy.** The reference test the declared cycle lifetime was measured under, for
    /// Annex XIII point 1(j), the other half of the requirement whose figure is
    /// [`BatteryData::expected_lifetime_cycles`], as plain text with no language. A cycle
    /// count without its test is not comparable between manufacturers, which is why the
    /// annex asks for both.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value, and so a
    /// build that knows only this key still reads a passport that carries it. It is never
    /// given a language and the Commission's projection leaves it out. New passports
    /// populate [`cycle_life_reference_test`](Self::cycle_life_reference_test). It carries
    /// no row in the content table, so it is optional and never barred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_lifetime_reference_test: Option<String>,

    /// Capacity threshold for exhaustion, as a percentage of rated capacity —
    /// Annex XIII point 1(k). Mandatory for EV batteries only; the Commission's
    /// guidance marks it "not to be filled" for LMT and industrial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity_threshold_for_exhaustion_pct: Option<f64>,

    /// Temperature range the battery can withstand **when not in use** — Annex
    /// XIII point 1(l).
    ///
    /// Not [`BatteryData::operating_temp_min_c`] and its pair, which describe
    /// the battery in service. The annex asks for both, and a battery tolerates
    /// more in storage than under load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_in_use_temperature_range: Option<TemperatureRange>,

    /// **Legacy.** The reference test the not-in-use range was measured under, for the second
    /// half of Annex XIII point 1(l), as plain text with no language.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value, and so a
    /// build that knows only this key still reads a passport that carries it. It is never
    /// given a language and the Commission's projection leaves it out. New passports
    /// populate [`not_in_use_temperature_range_test`](Self::not_in_use_temperature_range_test).
    /// It carries no row in the content table, so it is optional and never barred.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_in_use_temperature_reference_test: Option<String>,

    /// Period the commercial warranty for calendar life applies, in months —
    /// Annex XIII point 1(m), *"only if applicable (if commercial warranty
    /// envisaged)"*.
    ///
    /// A **duration**, not a date range: point 1 describes the model, and a
    /// warranty's start date is a property of an individual sale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commercial_warranty_period_months: Option<u32>,

    /// The **charge** C-rate of the relevant cycle-life test — Annex XIII point
    /// 1(p).
    ///
    /// Point 1(p) asks for the C-rate of the test, and the cycle-life test applies
    /// two: the rate the battery is charged at and the rate it is discharged at.
    /// This key holds the charge rate, which the Commission's guidance makes
    /// mandatory for electric vehicle and LMT batteries and applicable to some
    /// industrial ones. The discharge rate is
    /// [`cycle_life_discharge_c_rate`](Self::cycle_life_discharge_c_rate).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_life_test_c_rate: Option<f64>,

    /// The markings applied under **Art. 13(4) and (5)** — Annex XIII point 1(q).
    ///
    /// Point 1(q) was amended by **corrigendum C4, OJ L, 10.4.2026**, from
    /// "Article 13(3) and (4)" to "Article 13(4) and (5)". Art. 13 splits at the
    /// verb — paragraphs 1–3 say a battery *"shall bear a label"*, paragraphs 4
    /// and 5 say it *"shall be marked"* — so the corrigendum moves the point onto
    /// the two **marking** paragraphs, which is the coherent reading of a point
    /// whose own words are "the marking requirements".
    ///
    /// `battery/v2.6.0` and earlier are published and cite only Art. 13(4); see
    /// the errata note in `crate::schemas`.
    ///
    /// Text, and never read as the statement that the Art. 13(4) symbol is applied:
    /// that is [`separate_collection_symbol_applied`](Self::separate_collection_symbol_applied),
    /// which carries the point in the content table, as the guidance gives its format
    /// as a yes or a no. This text is optional, and stays readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marking_information: Option<String>,

    /// **Legacy.** The Art. 13(5) chemical symbol, where one applies — **an
    /// Annex XIII point 1(q) item**, since corrigendum C4 brought Art. 13(5)
    /// inside that point. The article names exactly two symbols, so this is
    /// closed.
    ///
    /// It holds **one** symbol, and a battery over both the cadmium and the lead
    /// threshold carries both, so it could not state that battery. Retained so a
    /// record written against v2.11.0 or earlier keeps its value, and so a build
    /// that knows only this key still reads a passport that carries it. New
    /// passports populate [`chemical_symbols`](Self::chemical_symbols).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hazard_symbol: Option<AsWritten<HazardSymbol>>,

    /// **Legacy.** Reference to the EU declaration of conformity under Art. 18 —
    /// Annex XIII point 1(r), as one bare string.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value,
    /// and so a build that knows only this key still reads a passport that
    /// carries it. New passports populate
    /// [`eu_declarations_of_conformity`](Self::eu_declarations_of_conformity),
    /// which states the media type and the digest of each document beside its link.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eu_declaration_of_conformity: Option<String>,

    /// **Legacy.** Information on the prevention and management of waste batteries
    /// required by Art. 74(1) points (a) to (f) — Annex XIII point 1(s), as one
    /// text.
    ///
    /// That information is several distinct items, and one text cannot say which
    /// answers which. Retained so a record written against v2.11.0 or earlier
    /// keeps its value under its own name, and **never read as any one of the
    /// items**: a rule that picked one would manufacture the distinction the
    /// split exists to record. New passports populate
    /// [`waste_battery_management`](Self::waste_battery_management).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_information: Option<String>,

    // ── v2.6.0 — Annex XIII points 2 and 3, the non-public tiers ────────────
    // Authorities read both. Repairers, remanufacturers, second-life operators and
    // recyclers read point 2. Neither is projected to AAS: both are documents and contacts, and
    // that submodel is a technical-data snapshot.
    /// Part numbers for components — Annex XIII point 2(b).
    ///
    /// `parts`, and `restricted` before schema v3.0.0: point 2 is available to notified bodies,
    /// market surveillance authorities **and** holders of a legitimate interest. The
    /// other half of 2(b) is [`BatteryData::spare_parts_contacts`].
    ///
    /// Optional detail, with no row in the content table: version 4 of the guidance
    /// gives the part numbers and the contacts as one data point, a link to documents,
    /// which [`spare_parts_document`](Self::spare_parts_document) carries. Stays
    /// readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub component_part_numbers: Option<Vec<String>>,

    /// Contact details of sources for replacement spares — Annex XIII point
    /// 2(b). `parts`, and `restricted` before schema v3.0.0.
    ///
    /// Optional detail, with no row in the content table: the point is carried by
    /// [`spare_parts_document`](Self::spare_parts_document). Stays readable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spare_parts_contacts: Option<String>,

    /// **Legacy.** Safety measures as one text — Annex XIII point 2(d).
    /// `restricted`.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value,
    /// and so a build that knows only this key still reads a passport that
    /// carries it. New passports populate
    /// [`safety_measures_document`](Self::safety_measures_document).
    ///
    /// Distinct from [`BatteryData::extinguishing_agent`], which Annex VI
    /// Part A point 9 makes *public*: the same subject matter sits in two tiers
    /// because two annexes ask for it at two levels of detail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_measures: Option<String>,

    /// **Legacy.** Results of the test reports proving compliance with this
    /// Regulation and any act adopted under it — **Annex XIII point 3**, as one
    /// text.
    ///
    /// Retained so a record written against v2.11.0 or earlier keeps its value,
    /// and so a build that knows only this key still reads a passport that
    /// carries it. New passports populate
    /// [`test_report_document`](Self::test_report_document).
    ///
    /// `conformity`: point 3 is the one tier reserved to authorities alone. A
    /// holder of a legitimate interest does not receive it, and neither does the
    /// public.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_report_results: Option<String>,

    // ── v2.6.0 — Annex XIII point 4, the rest of the individual-battery tier ─
    /// Measured performance and durability for **this** battery — Annex XIII
    /// point 4(a). See [`DynamicPerformance`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic_performance: Option<Box<DynamicPerformance>>,

    /// Where this battery is in its life — Annex XIII point 4(c).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_status: Option<AsWritten<BatteryStatus>>,

    /// Recorded use history for **this** battery — Annex XIII point 4(d). See
    /// [`UsageHistory`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usage_history: Option<Box<UsageHistory>>,

    // ── v2.10.0 — Art. 47 declaration ───────────────────────────────────
    /// The operator's declaration against Art. 47, first paragraph: whether it
    /// is subject to the due diligence chapter or under its turnover threshold.
    ///
    /// Read only for a battery placed on the market from 18 August 2028 that is
    /// not second-life, because only there does `dueDiligenceUrl` turn on it.
    /// Absent is **not** an exemption: such a battery's first publish is refused
    /// until it is declared. See [`DueDiligenceOperatorScope`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_diligence_operator_scope: Option<DueDiligenceOperatorScope>,

    // ── v2.12.0 — typed document references, waste items, symbols ────────
    // Each new key sits beside the one it improves on, which stays as it was: a
    // passport written by this build is read by a build that knows only the
    // earlier keys, and a build refuses a known key in a new shape. A key goes
    // under a new name, never into a new type.
    /// **Legacy.** The EU declaration of conformity under Art. 18 — Annex XIII
    /// point 1(r) — as one typed reference. Retained so a record written against
    /// v2.12.0 keeps its value. New passports populate
    /// [`eu_declarations_of_conformity`](Self::eu_declarations_of_conformity).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eu_declaration_of_conformity_document: Option<DocumentReference>,

    /// The dismantling information — Annex XIII point 2(c) — as typed references to
    /// the documents, one to each. `dismantling`, and `restricted` before schema v3.0.0. Supersedes
    /// [`disassembly_instructions_url`](Self::disassembly_instructions_url).
    ///
    /// A list, as version 4 of the Commission's guidance asks for "web link(s)" to
    /// "document(s)": never empty and never repeating, in the schema and in the type. The
    /// key keeps its name. See [`DocumentList`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dismantling_information_document: Option<DocumentList>,

    /// The documents giving the spare part replacement details — Annex XIII point
    /// 2(b) — as typed references, one to each. `parts`, and `restricted` before schema v3.0.0.
    ///
    /// **Beside**, and not in place of,
    /// [`component_part_numbers`](Self::component_part_numbers) and
    /// [`spare_parts_contacts`](Self::spare_parts_contacts): those two state the
    /// part numbers and the contacts themselves, and both stay current. Version 4 of
    /// the Commission's guidance gives the two as **one** data point, data point 47,
    /// as "web link(s) to the document(s) and corresponding integrities", so this is
    /// the key that carries the point in the content table: any one reference
    /// satisfies it, and the other two are optional.
    ///
    /// A list, never empty and never repeating, in the schema and in the type. See
    /// [`DocumentList`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spare_parts_document: Option<DocumentList>,

    /// The documents setting out the safety measures — Annex XIII point 2(d) — as
    /// typed references, one to each. `safety`, and `restricted` before schema v3.0.0. Supersedes
    /// [`safety_measures`](Self::safety_measures).
    ///
    /// A list, never empty and never repeating, in the schema and in the type. See
    /// [`DocumentList`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety_measures_document: Option<DocumentList>,

    /// The test reports proving compliance with the Regulation and any act
    /// adopted under it — **Annex XIII point 3** — as typed references to the
    /// documents, one to each. `conformity`. Supersedes
    /// [`test_report_results`](Self::test_report_results).
    ///
    /// A list, never empty and never repeating, in the schema and in the type. See
    /// [`DocumentList`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_report_document: Option<DocumentList>,

    /// The Art. 74(1) points (a) to (f) waste-battery information, one text per
    /// item — Annex XIII point 1(s). Supersedes
    /// [`waste_battery_information`](Self::waste_battery_information). See
    /// [`WasteBatteryManagement`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waste_battery_management: Option<WasteBatteryManagement>,

    /// Every Art. 13(5) chemical symbol the battery is marked with — Annex XIII
    /// point 1(q). A battery over both the cadmium and the lead threshold carries
    /// both. Supersedes [`hazard_symbol`](Self::hazard_symbol).
    ///
    /// A list, each symbol stated once: a repeat is refused on construction and on
    /// read, as the schema's `uniqueItems` refuses it. An empty list states nothing:
    /// a battery that carries no symbol leaves the key out. See [`ChemicalSymbols`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chemical_symbols: Option<ChemicalSymbols>,

    /// The detailed composition of the battery, as free text keyed by language, for Annex XIII
    /// point 2(a). `composition`, and `restricted` before schema v3.0.0.
    ///
    /// Beside, and not instead of, the structured
    /// [`cathode_material`](Self::cathode_material),
    /// [`anode_material`](Self::anode_material) and
    /// [`electrolyte_material`](Self::electrolyte_material), which carry the
    /// active materials by weight and stay readable as optional detail. Version 4 of
    /// the Commission's guidance gives the detailed composition (data point 46) as
    /// "free text", so this is the key that carries the point in the content table.
    /// The Commission's semantic model keys it by language, and so does this field. See
    /// [`LocalizedText`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detailed_composition: Option<LocalizedText>,

    /// The extinguishing agent usable on this battery, for Annex VI Part A point 9, as text
    /// keyed by language. Supersedes
    /// [`usable_extinguishing_agent`](Self::usable_extinguishing_agent), which holds the
    /// text with no language and stays readable.
    ///
    /// Named for the Commission's element `extinguishingAgent`. It carries the row of the
    /// point in the content table. See [`LocalizedText`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extinguishing_agent: Option<LocalizedText>,

    /// The reference test the declared cycle lifetime was measured under, for Annex XIII
    /// point 1(j), as text keyed by language. Supersedes
    /// [`expected_lifetime_reference_test`](Self::expected_lifetime_reference_test), which
    /// holds the text with no language and stays readable.
    ///
    /// Named for the Commission's element `cycleLifeReferenceTest`, beside
    /// [`cycle_life_test_c_rate`](Self::cycle_life_test_c_rate) and
    /// [`cycle_life_discharge_c_rate`](Self::cycle_life_discharge_c_rate), the two C-rates
    /// of the same test. It carries the row of the point in the content table. See
    /// [`LocalizedText`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_life_reference_test: Option<LocalizedText>,

    /// The reference test the not-in-use temperature range was measured under, for the second
    /// half of Annex XIII point 1(l), as text keyed by language. Supersedes
    /// [`not_in_use_temperature_reference_test`](Self::not_in_use_temperature_reference_test),
    /// which holds the text with no language and stays readable.
    ///
    /// Named for the Commission's element `notInUseTemperatureRangeTest`. The Commission's
    /// model states it inside the range, and requires both. It carries the row of the point
    /// in the content table. See [`LocalizedText`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_in_use_temperature_range_test: Option<LocalizedText>,

    // ── v2.12.0 — model-level values, all optional ───────────────────────────
    // Each is stored as declared. None is computed from another, from the
    // figures beside it, or from the passport envelope.
    /// The **discharge** C-rate of the relevant cycle-life test — Annex XIII point
    /// 1(p), the half of the point that
    /// [`cycle_life_test_c_rate`](Self::cycle_life_test_c_rate), the charge rate,
    /// does not state. Optional for every category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle_life_discharge_c_rate: Option<f64>,

    /// The product number of the battery — Annex VI Part A point 2, which has
    /// the label bear the information identifying the battery in accordance with
    /// Art. 38(6): a model identification and a batch or serial number, *"or
    /// product number or another element allowing their identification"*.
    ///
    /// Stands beside [`battery_model_id`](Self::battery_model_id), the passport's
    /// `batchId` and its `serialNumber`, which carry the point; none of the three
    /// needs this one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_product_number: Option<String>,

    /// Another element that allows the battery to be identified — Art. 38(6) of
    /// Regulation (EU) 2023/1542, as for
    /// [`battery_product_number`](Self::battery_product_number). It holds no
    /// language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battery_other_identification_element: Option<String>,

    /// The certified usable battery energy of the model, in kilowatt-hours.
    ///
    /// Beside [`rated_capacity_kwh`](Self::rated_capacity_kwh) and
    /// [`rated_energy_wh`](Self::rated_energy_wh), the other model-level energy
    /// values, and not in [`DynamicPerformance`], whose
    /// [`remaining_usable_energy_kwh`](DynamicPerformance::remaining_usable_energy_kwh)
    /// is what **one** battery holds now. Annex VII Part A names no such figure,
    /// and the certified energy its state of certified energy is a percentage of is
    /// this one, so it is stated, never computed from either.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub certified_usable_energy_kwh: Option<f64>,

    /// The ratio between the nominal battery power and the battery energy, in
    /// watts per watt-hour, as declared — Annex IV Part B point 2, one of the
    /// elements that explain the measurements of Part A.
    ///
    /// Stored as declared, never computed from
    /// [`original_power_capability_w`](Self::original_power_capability_w) and
    /// [`rated_energy_wh`](Self::rated_energy_wh): the two are not necessarily
    /// the nominal power and the energy the ratio was declared for. A watt per
    /// watt-hour is a reciprocal hour, the unit a C-rate is stated in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_to_energy_ratio_w_per_wh: Option<f64>,

    /// The self-discharge rate of the model when new, with the unit it is stated
    /// in. `public`, and `restricted` before schema v3.0.0.
    ///
    /// Not [`StateOfHealth`]'s current rate or its series, which belong to one
    /// battery and sit in the individual tier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_self_discharge_rate: Option<SelfDischargeRate>,

    /// The third-party assurances of the recognised due diligence schemes the
    /// operator takes part in, one reference to each assurance document. Art. 53
    /// of Regulation (EU) 2023/1542 has the Commission recognise due diligence
    /// schemes, and Art. 51 has a notified body verify the policy of an operator
    /// that does not rely on one.
    ///
    /// Beside [`due_diligence_url`](Self::due_diligence_url), the address of the
    /// report of Art. 52(3). A list, each assurance stated once: a repeat is
    /// refused on construction and on read, as the schema's `uniqueItems` refuses
    /// it. An empty list is refused, since it states nothing: a battery with no
    /// assurance leaves the key out. See [`DocumentList`], the list the document
    /// keys of guidance data points 47 to 50 use too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_diligence_assurances: Option<DocumentList>,

    // ── v2.12.0 — the carbon footprint declaration ───────────────────────────
    /// The carbon footprint declaration of Art. 7 of Regulation (EU) 2023/1542 for
    /// this battery model at one plant — **Annex XIII point 1(c)**. See
    /// [`CarbonFootprintDeclaration`].
    ///
    /// The Commission's guidance has the declaration not filled or displayed as of
    /// February 2027, until an implementing act sets its format, so the content
    /// table bars it for every category and a first publish refuses a passport that
    /// states it. A draft may. The legacy
    /// [`carbon_footprint_class`](Self::carbon_footprint_class) and its ruleset stay
    /// readable and stay barred, as does [`co2e_per_unit_kg`](Self::co2e_per_unit_kg).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon_footprint_declaration: Option<CarbonFootprintDeclaration>,

    // ── v2.12.0 — a range for each voltage, and the symbol stated ────────────
    /// The temperature range [`minimal_voltage_v`](Self::minimal_voltage_v) is stated at —
    /// Annex XIII point 1(h), *"when relevant"*. Stands beside
    /// [`voltage_temperature_range`](Self::voltage_temperature_range), the one range the
    /// three voltages share, which stays: a reader takes the range a voltage states and the
    /// shared one where it states none. Nothing is derived: a voltage with no range of its
    /// own is not given the shared one in the data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimal_voltage_temperature_range: Option<TemperatureRange>,

    /// The temperature range [`nominal_voltage_v`](Self::nominal_voltage_v) is stated at.
    /// See [`minimal_voltage_temperature_range`](Self::minimal_voltage_temperature_range).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nominal_voltage_temperature_range: Option<TemperatureRange>,

    /// The temperature range [`maximum_voltage_v`](Self::maximum_voltage_v) is stated at.
    /// See [`minimal_voltage_temperature_range`](Self::minimal_voltage_temperature_range).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximum_voltage_temperature_range: Option<TemperatureRange>,

    /// Whether the marking requirement of **Art. 13(4)** of Regulation (EU) 2023/1542, the
    /// symbol for separate collection, is met — Annex XIII point 1(q): on the battery or, where
    /// the article allows it, on its packaging and the documents that come with it. Absent when
    /// nothing is stated.
    ///
    /// No battery is exempt from the symbol, so `false` says that the requirement is not met, and
    /// a first publish refuses it.
    ///
    /// An explicit statement and never an inference: [`marking_information`](Self::marking_information)
    /// holds the markings as text, and a text that says something is not the statement that
    /// this symbol is on the battery. It carries the row of the marking point in the content
    /// table.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub separate_collection_symbol_applied: Option<bool>,

    // ── v3.0.0 ───────────────────────────────────────────────────────────
    /// The EU declarations of conformity under Art. 18 — Annex XIII point 1(r) — as typed
    /// references, one to each document, for example one for each language it is drawn up in.
    /// Supersedes
    /// [`eu_declaration_of_conformity_document`](Self::eu_declaration_of_conformity_document),
    /// which holds one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eu_declarations_of_conformity: Option<DocumentList>,
}

/// A key that is there is stated, also when its value is `null`.
fn stated_even_as_null<'de, D>(deserializer: D) -> Result<Option<Option<f64>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

impl crate::product_group::payload::ProductGroupPayload for BatteryData {
    fn cross_field_errors(&self) -> Vec<crate::field_error::FieldError> {
        super::cross_field::cross_field_errors(self)
    }

    /// Annex XIII, and the Commission's guidance on its data points.
    fn mandatory_content(&self) -> Option<&dyn crate::product_group::MandatoryContent> {
        Some(self)
    }

    /// The manufacturing plant the carbon footprint declaration names, when it
    /// names one by identifier.
    fn actor_identifiers(&self) -> Vec<(&'static str, &crate::identifier::ActorIdentifier)> {
        self.carbon_footprint_declaration
            .as_ref()
            .and_then(|declaration| declaration.manufacturing_plant_identifier.as_ref())
            .map(|identifier| {
                vec![(
                    "/carbonFootprintDeclaration/manufacturingPlantIdentifier",
                    identifier,
                )]
            })
            .unwrap_or_default()
    }

    fn product_identifier(&self) -> Option<&ProductIdentifier> {
        Some(&self.product_identifier)
    }

    /// Annex XIII §1 — the manufacturer's battery model identifier, as it
    /// appears on the label or in the technical documentation.
    fn model_identifier(&self) -> Option<&str> {
        self.battery_model_id.as_deref()
    }

    /// Annex XIII declares hazardous substances through its own point-2 and
    /// point-3 fields, not through a REACH candidate-list declaration, so this
    /// schema carries no `svhcSubstances`.
    fn svhc_substances(&self) -> Option<&[crate::product_group::SvhcSubstance]> {
        None
    }

    /// Art. 1(3)'s five categories. Always present: the field is required and
    /// the enum is closed, so a battery always states which one it is.
    fn product_category(&self) -> Option<&str> {
        Some(self.battery_type.wire_str())
    }
}
