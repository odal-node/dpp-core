//! [`AnnexIHeader`] — the rows above the Annex I table.

use serde::{Deserialize, Serialize};

use super::field::AnnexIField;
use super::format::format_date;
use super::headings;
use crate::unsold_goods::{DisclosureScope, LegalEntityIdentifier, UnsoldGoodsReport};

/// The header block of Annex I, Section 2: who is disclosing and for which year.
///
/// The act prints "Type of identifier" and "Type of disclosure" as rows of
/// checkboxes. Here each carries the option the report chose, written as the
/// act words it, and a host that draws checkboxes ticks the box that option
/// names. The rows are in the act's order: name, identifier, type of identifier,
/// type of disclosure, start date, end date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnexIHeader {
    /// "Name of the legal entity", note (a).
    pub entity_name: AnnexIField,
    /// "Identifier of the legal entity", note (b).
    pub identifier: AnnexIField,
    /// "Type of identifier": `EUID`, or `Other, namely:` and the scheme.
    pub identifier_type: AnnexIField,
    /// "Type of disclosure", note (c): the standalone option, or the
    /// consolidated one, whose wording ends where [`Self::undertakings`] begins.
    pub disclosure_type: AnnexIField,
    /// The subsidiaries or member undertakings a consolidated disclosure
    /// includes, note (c), in the order the report lists them. Empty for a
    /// standalone disclosure.
    pub undertakings: Vec<String>,
    /// "Financial year – start date", as dd/mm/yyyy.
    pub financial_year_start: AnnexIField,
    /// "Financial year – end date", as dd/mm/yyyy.
    pub financial_year_end: AnnexIField,
}

impl AnnexIHeader {
    pub(super) fn from_report(report: &UnsoldGoodsReport) -> Self {
        let entity = &report.entity;
        let identifier_type = match &entity.identifier {
            LegalEntityIdentifier::Euid { .. } => headings::IDENTIFIER_TYPE_EUID.to_owned(),
            LegalEntityIdentifier::Other { scheme, .. } => {
                format!("{} {scheme}", headings::IDENTIFIER_TYPE_OTHER)
            }
        };
        let (disclosure_type, undertakings) = match &entity.scope {
            DisclosureScope::Standalone => (headings::DISCLOSURE_STANDALONE, Vec::new()),
            DisclosureScope::Consolidated { undertakings } => {
                (headings::DISCLOSURE_CONSOLIDATED, undertakings.clone())
            }
        };
        Self {
            entity_name: AnnexIField::new(headings::ENTITY_NAME, entity.name.clone()),
            identifier: AnnexIField::new(
                headings::ENTITY_IDENTIFIER,
                entity.identifier.value().to_owned(),
            ),
            identifier_type: AnnexIField::new(headings::IDENTIFIER_TYPE, identifier_type),
            disclosure_type: AnnexIField::new(headings::DISCLOSURE_TYPE, disclosure_type),
            undertakings,
            financial_year_start: AnnexIField::new(
                headings::FINANCIAL_YEAR_START,
                format_date(report.financial_year.start),
            ),
            financial_year_end: AnnexIField::new(
                headings::FINANCIAL_YEAR_END,
                format_date(report.financial_year.end),
            ),
        }
    }
}
