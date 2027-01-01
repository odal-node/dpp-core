//! Which battery passport data points a given battery category actually owes.
//!
//! The schema deliberately declares almost every Annex XIII field optional, and
//! that is not laxity: the obligations are **per category**. A field mandatory
//! for an electric-vehicle battery may be *"not to be filled/displayed"* for an
//! LMT one, and requiring it in JSON Schema would make a lawful industrial
//! battery unrepresentable. The constraint belongs here, where it can be
//! expressed as a function of the category.
//!
//! # Source
//!
//! The Commission's *Guidance Document: Digital Batteries Passport, data
//! points by category*, **version 5 (23 December 2026)**, 5th edition. The
//! table was first read in full against version 1.0 (28 July 2026), compared
//! with version 2.0 (15 August 2026) line by line, read again in full against
//! version 4 (19 November 2026) and then against version 5, whose wording it
//! follows. Its table has one row per data point and one column per category,
//! which is the shape of the `REQUIREMENTS` table below, so a reviewer can diff
//! the two directly rather than reconstructing the mapping.
//!
//! Version 5 keeps the numbers of version 4 and changes these rows:
//!
//! - **Data points 61 to 66 and 68 to 71**, the state of health and the use: a new
//!   battery can leave them without a value, and 68 to 71 are *"mandatory as soon as
//!   the battery starts to be used"*, where version 4 said *"applicable"*. See
//!   [`awaits_use`].
//! - **Data points 62 to 66** are mandatory for an LMT battery *"if the battery has a
//!   management system"*. Every LMT battery has one that holds these parameters, by
//!   Art. 14(1), so the rows stay mandatory.
//! - **Data point 13** can be left empty when no hazardous substance is present, and
//!   57 and 58 when they are not applicable.
//! - **New data point 72**, voluntary data, optional for every category.
//!
//! Version 4 differs from version 2.0 in these ways, and each is recorded where
//! the row it touches is:
//!
//! - **New data point 40**, the discharge C-rate of the cycle-life test, which is
//!   `Optional` for every category. That shifts 2.0's data points 40 to 44 to 41
//!   to 45 and its 45 to 46, and merges 2.0's 46 and 47 (part numbers, and the
//!   contacts of sources for spares) into one data point, 47. Data points 48 to
//!   71 keep their numbers.
//! - **A format in square brackets for each data point**: a unit, a code list,
//!   *"[Yes/No]"*, *"[free text]"*, or *"[web link(s) to the document(s) and
//!   corresponding integrities]"*. Three of them decide which key carries a
//!   point (41, 46 and 47), and the rows moved to follow them.
//! - **Data point 19** is *"required from 18 August 2028"* and cites Article
//!   52(3), where 2.0 said August 2027 and Article 48(1).
//! - **Data point 25**, the rated capacity of Annex XIII point 1(g), is *"not to
//!   be filled/displayed"* as a repetition of data point 11, as it was in 2.0,
//!   and has no row, like data point 16.
//! - **Applicability wording** for data points 51 to 71 on industrial batteries
//!   (*"only for rechargeable batteries"*, *"only for stationary battery energy
//!   storage systems and if they have a battery management system"*, *"applicable
//!   as soon as the battery starts to be used"*), where 2.0 said *"if applicable"*.
//!   None changes a level.
//! - **A column for the type of information**, which agrees with the battery
//!   schema's disclosure classes, and dates made precise (*"as of 18 February
//!   2027"*) for data points 17 to 23 and 45.
//!
//! Its industrial scope is batteries with a capacity greater than 2 kWh, as in Art. 77(1). This
//! module does not see capacity, so it answers for the `industrial` category as a whole, and
//! [`super::passport_scope`] says which batteries owe a passport.
//!
//! **The guidance covers EV, LMT and industrial batteries only.** It says
//! nothing about portable or SLI batteries, so this module answers
//! [`Requirement::Unknown`] for them rather than guessing. Silence in the source
//! is not permission, and it is not prohibition either.
//!
//! # What this table is not
//!
//! It is **not** a row-for-row copy of the guidance's 72 data points, and the
//! two cannot be diffed on length. This table keys on the wire names of
//! *product group-data* fields, so a guidance row whose content lives on the passport
//! envelope has no row here and is enforced elsewhere:
//!
//! - Data points 3 and 4 (manufacturer name; postal address) are
//!   `manufacturer.name` and `manufacturer.address`, which the domain's own
//!   `Passport::validate` already requires to be non-empty.
//! - Data point 2 (identity of who is registering or is responsible for the
//!   passport) is carried by the responsible-operator and operator-identifier
//!   envelope fields.
//!
//! An omission here is therefore only meaningful for a data point that *does*
//! map to a product group-data field.
//!
//! # Where all 72 rows went
//!
//! Every guidance row has been walked against the model. The difference between
//! 72 and this table's length is accounted for as follows, so a future reader
//! can check the claim rather than take it:
//!
//! - **Envelope, not product group data**: data points 2, 3 and 4 (registrant
//!   identity; manufacturer name; postal address), enforced as above. Data point 5
//!   (manufacturer web and email) is *"Optional, to be filled if such data is
//!   available"*, so it carries no obligation to enforce.
//! - **Optional, so no row**: data points 5, 40 (the discharge C-rate of the
//!   cycle-life test) and 72 (voluntary data). The table has no `Optional` level, and a field with no row
//!   is owed by no category and barred in none.
//! - **One row for each value of a block**: data points 51 to 60, the ten figures of
//!   `DynamicPerformance`, 61 to 66, the state of health, 68 to 71, the use history, and the ten
//!   waste items of data point 44. A row for the block would be met by a block with nothing in
//!   it.
//! - **One point, one key**: data point 47 is the part numbers and the contacts of
//!   sources for spares as one point, carried by `sparePartsDocument`, so
//!   `componentPartNumbers` and `sparePartsContacts` have no row. Data point 46 is
//!   carried by `detailedComposition` and 41 by `separateCollectionSymbolApplied`,
//!   the keys of the formats the guidance gives them, so the structured composition and
//!   `markingInformation` have none. The extinguishing agent (Annex VI Part A point 9)
//!   and the reference tests of Annex XIII points 1(j) and 1(l) are carried by
//!   `extinguishingAgent`, `cycleLifeReferenceTest` and `notInUseTemperatureRangeTest`,
//!   the keys that state the text by language, so the plain-text keys they supersede
//!   have none.
//! - **Deferred by the guidance**: data points 17 to 23 and 45 are *"not to be
//!   filled/displayed as of 18 February 2027"*. The seven with a modelled field
//!   (`carbonFootprintDeclaration`, `carbonFootprintClass`, `dueDiligenceUrl`, and
//!   the four recycled-content shares of points 20 to 23) are listed below as
//!   `NotApplicable`; point 45 (instructions for use) has no field at all, which is
//!   the correct state for a data point whose format has not been specified, and
//!   point 18 (the carbon footprint label) has none of its own, since the label
//!   shows what the declaration of point 17 holds. `co2ePerUnitKg` is barred beside
//!   point 17: it is not the declaration, but a figure labelled carbon footprint in
//!   a passport states one the guidance says not to display.
//! - **Repeated by another data point**: data point 16 (Annex XIII point 1(b), the
//!   material composition, whose constituents are separately mandatory as Annex VI
//!   Part A points 7, 8 and 10, data points 12, 13 and 15, and enforced there) and
//!   data point 25 (Annex XIII point 1(g), the rated capacity, which repeats data
//!   point 11). Both are *"not to be filled/displayed"* and have no row. The Ah
//!   figure of point 25 would be a top-level key no schema declares:
//!   `dynamicPerformance.ratedCapacityAh` is data point 51, the measured figure.
//!
//! Four omissions were found and closed by this audit's first pass: points 1,
//! 7, 8 and 9 — the unique identifier, model identification, place of
//! manufacture and date of manufacture — all mandatory for every covered
//! category, and none of which any battery schema version had ever declared.
//!
//! # The table is a snapshot; some rows turn on facts
//!
//! `REQUIREMENTS` records each obligation as of February 2027, which is what the
//! guidance states, and it stays that way so the two can still be diffed. A row
//! whose answer changes on a date, or turns on facts about the battery, is
//! resolved beside the table rather than in it. There are two kinds. The rows a new battery
//! can leave without a value turn on [`BatteryUse`](crate::batteries::battery_use::BatteryUse).
//! Data point 19, `dueDiligenceUrl`, turns on a date: the guidance has the passport carry it from 18 August 2028
//! (Art. 52(3)), subject to Art. 47's two exemptions (see [`super::due_diligence`]).
//! Art. 48(1) makes the due diligence obligations themselves apply from 18 August
//! 2027, and that date is not this row's. Every function here
//! therefore takes the [`BatteryFacts`](crate::batteries::battery_facts::BatteryFacts) such a row reads, and every other row
//! ignores them.

mod requirement;
#[cfg(test)]
mod tests;

pub use requirement::*;
