//! The English wording of Annex I, Section 2, in one place.
//!
//! **Commission Implementing Regulation (EU) 2026/2, Annex I, Section 2**, read
//! against the Official Journal text (OJ L, 10.2.2026). Every heading, option and
//! marker this module writes is a constant here and nowhere else, so that a
//! translation, or a correction to the act, changes this file alone.
//!
//! The act prints each note letter as a superscript after its heading. It is
//! written here in parentheses after the text, as in the act's own listing of the
//! notes, and a host that wants a superscript can split it off.
//!
//! The act prints the table once, with its two table rows blank, and gives the
//! measures rows the letters (i) and (j), although note (i) is also the note for
//! the waste treatment operations: the act uses the letter twice, and the
//! wording below keeps it as printed.

// ── The header block ────────────────────────────────────────────────────────

/// Note (a).
pub const ENTITY_NAME: &str = "Name of the legal entity (a)";
/// Note (b).
pub const ENTITY_IDENTIFIER: &str = "Identifier of the legal entity (b)";
/// The row's label carries no note letter in the act.
pub const IDENTIFIER_TYPE: &str = "Type of identifier";
/// The first option of "Type of identifier".
pub const IDENTIFIER_TYPE_EUID: &str = "EUID";
/// The second option of "Type of identifier"; the scheme follows it.
pub const IDENTIFIER_TYPE_OTHER: &str = "Other, namely:";
/// Note (c).
pub const DISCLOSURE_TYPE: &str = "Type of disclosure (c)";
/// The first option of "Type of disclosure".
pub const DISCLOSURE_STANDALONE: &str = "Standalone disclosure";
/// The second option of "Type of disclosure"; the undertakings follow it.
pub const DISCLOSURE_CONSOLIDATED: &str =
    "Consolidated disclosure including the following subsidiaries or member undertakings:";
/// The en dash is the act's.
pub const FINANCIAL_YEAR_START: &str = "Financial year – start date";
/// The en dash is the act's.
pub const FINANCIAL_YEAR_END: &str = "Financial year – end date";

// ── The column headings ─────────────────────────────────────────────────────

/// Note (d), which the act prints after the heading's parenthesis "(CN code)".
pub const COLUMN_PRODUCT_CATEGORY: &str = "Product category (CN code) (d)";
/// Note (e).
pub const COLUMN_DESCRIPTION: &str = "Description (e)";
/// Note (f).
pub const COLUMN_UNITS: &str = "Number of units discarded (f)";
/// Note (g).
pub const COLUMN_WEIGHT: &str = "Total weight of units discarded (kg) (g)";
/// A question, and the act's wording includes its question mark.
pub const COLUMN_PACKAGING: &str = "Packaging included in the weight of units discarded?";
/// Note (h).
pub const COLUMN_REASON: &str = "Reason for discarding (h)";
/// The group over the last six columns. Note (i).
pub const GROUP_WASTE_TREATMENT: &str = "Waste treatment operations (i)";
/// The group over recycling, other recovery, disposal and total destruction.
pub const GROUP_DESTRUCTION: &str = "Destruction";
/// Under "Waste treatment operations", outside "Destruction".
pub const COLUMN_PREPARING_FOR_REUSE: &str = "Preparing for reuse (in %)";
/// Under "Destruction".
pub const COLUMN_RECYCLING: &str = "Recycling (in %)";
/// Under "Destruction".
pub const COLUMN_OTHER_RECOVERY: &str = "Other recovery, e.g. energy recovery (in %)";
/// Under "Destruction".
pub const COLUMN_DISPOSAL: &str = "Disposal (in %)";
/// Under "Destruction": the act's heading for the column whose value note (i) defines.
pub const COLUMN_TOTAL_DESTRUCTION: &str = "Total destruction (in %)";
/// Under "Waste treatment operations", outside "Destruction".
pub const COLUMN_UNKNOWN: &str = "Unknown (in %)";

// ── The narrative rows ──────────────────────────────────────────────────────

/// The act letters this row (i); see the module note.
pub const MEASURES_TAKEN: &str =
    "Measures taken to prevent the destruction of unsold consumer products (i)";
/// Note (j).
pub const MEASURES_PLANNED: &str =
    "Measures planned to prevent the destruction of unsold consumer products (j)";

// ── Cell values ─────────────────────────────────────────────────────────────

/// Note (f) and note (g): "accompanying the disclosed value with ‘±’".
pub const ESTIMATE_MARKER: &str = "±";
/// The packaging column's first option.
pub const YES: &str = "Yes";
/// The packaging column's second option.
pub const NO: &str = "No";
/// Each percentage cell of the act's table is printed with this sign after the figure.
pub const PERCENT_SIGN: &str = "%";
/// Separates the CN codes of a line that carries several, note (f).
///
/// The act prescribes no separator; this one is the library's.
pub const CN_CODE_SEPARATOR: &str = ", ";

// ── The reason cell ─────────────────────────────────────────────────────────

/// The wording that names the delegated act and article a reason cell refers to.
///
/// Note (h) asks the reason to "refer to the reasons listed in delegated acts
/// adopted pursuant to Article 25(5)" and prescribes no wording for the
/// reference, so this is the library's. The point's letter follows, in
/// parentheses.
pub const REASON_REFERENCE: &str = "Delegated Regulation (EU) 2026/296, Article 2, point";
/// Between the reference and the line's own detail. The library's, as above.
pub const REASON_DETAIL_SEPARATOR: &str = ": ";
