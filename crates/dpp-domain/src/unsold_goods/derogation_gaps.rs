//! [`derogations_missing_documents`] — a year's disclosure lines that cite a
//! derogation whose documentation is not all held.

use serde::Serialize;

use super::aggregation::{LineDescriptions, aggregate};
use super::evidence::{EvidenceKind, EvidenceRequirement, derogation_evidence};
use super::exemption::EnterpriseSize;
use super::financial_year::FinancialYear;
use super::line::DiscardedProductLine;
use super::record::DiscardRecord;

/// One record of a line that lacks documents its derogation needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingDocuments {
    /// The record's position in the slice the view was made from.
    pub index: usize,
    /// The Del. Reg. (EU) 2026/296 Art. 3 requirements no held document meets, in
    /// the order the act lists them.
    pub missing: Vec<EvidenceRequirement>,
}

/// A line of the disclosure that cites a derogation while some of its records lack a
/// document Art. 3 lists for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndocumentedDerogation {
    /// The line as `aggregate` makes it from the whole year.
    pub line: DiscardedProductLine,
    /// The records of the line that lack documents, in the order they were given.
    /// Records of the line that hold everything are not listed.
    pub records: Vec<MissingDocuments>,
}

/// The lines of a financial year's disclosure that cite a derogation, while some of
/// their records lack a document the act lists for it.
///
/// Impl. Reg. (EU) 2026/2 Annex III, "Verification of disclosed derogations":
/// "Derogations are presumed to be applicable when documentation required under
/// delegated acts adopted pursuant to Article 25(5) of Regulation (EU) 2024/1781 is
/// made available by the economic operator". That documentation is Del. Reg. (EU)
/// 2026/296 Art. 3. A discloser can run the check before publishing: a line listed
/// here is one whose derogation an authority could not presume.
///
/// - **No new data.** `held[i]` is the kinds of document held for `records[i]`, as
///   [`DiscardRecord::missing_evidence`] takes them, which this reuses. A record
///   with no entry in `held` holds nothing.
/// - **Lines as `aggregate` makes them.** A record falls in the line `aggregate` files
///   it under, from the same year, so the view agrees with the table: records that
///   differ in category, derogation, label or packaging answer are different
///   lines, and a record `aggregate` leaves out belongs to none and is not listed.
/// - **Art. 3 only.** The delivery documentation and the statement on treatment that
///   Impl. Reg. (EU) 2026/2 Art. 4 has an operator keep are required of every record, not
///   of a derogation, and are not what this lists. A record that cites none is never
///   listed. An operator outside Arts. 24(1) and 25(1) (`size`) is required to show
///   nothing, so for it the view is empty.
/// - **A gap is not a breach.** Art. 3 excepts information the competent authority
///   already has under another act, which only the caller knows: see
///   [`DiscardRecord::missing_evidence`].
///
/// The result is empty when nothing is missing. Lines come in the order `aggregate`
/// gives them.
#[must_use]
pub fn derogations_missing_documents<H: AsRef<[EvidenceKind]>>(
    records: &[DiscardRecord],
    held: &[H],
    year: &FinancialYear,
    size: EnterpriseSize,
    descriptions: &LineDescriptions,
) -> Vec<UndocumentedDerogation> {
    let lines = aggregate(records, year, descriptions).lines;
    let mut gaps: Vec<Vec<MissingDocuments>> = lines.iter().map(|_| Vec::new()).collect();

    for (index, record) in records.iter().enumerate() {
        let Some(reason) = record.reason else {
            continue;
        };
        let held = held.get(index).map_or(&[][..], AsRef::as_ref);
        let cited = derogation_evidence(reason);
        let missing: Vec<EvidenceRequirement> = record
            .missing_evidence(size, held)
            .into_iter()
            .filter(|requirement| cited.contains(requirement))
            .collect();
        if missing.is_empty() {
            continue;
        }

        // The line the record is filed under is the one `aggregate` makes of it alone;
        // the whole year's line is the one with the same key.
        let Some(own) = aggregate(std::slice::from_ref(record), year, &LineDescriptions::new())
            .lines
            .pop()
        else {
            continue;
        };
        if let Some(position) = lines.iter().position(|line| same_line(line, &own)) {
            gaps[position].push(MissingDocuments { index, missing });
        }
    }

    lines
        .into_iter()
        .zip(gaps)
        .filter(|(_, records)| !records.is_empty())
        .map(|(line, records)| UndocumentedDerogation { line, records })
        .collect()
}

/// Whether two lines have the key `aggregate` files records under: categories,
/// derogation, label (the line's `reason_detail`) and packaging answer.
fn same_line(a: &DiscardedProductLine, b: &DiscardedProductLine) -> bool {
    a.cn_categories == b.cn_categories
        && a.reason == b.reason
        && a.reason_detail == b.reason_detail
        && a.packaging_included == b.packaging_included
}
