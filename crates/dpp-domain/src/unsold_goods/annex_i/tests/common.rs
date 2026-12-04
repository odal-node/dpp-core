//! The report the presentation tests start from.

use chrono::NaiveDate;

use crate::unsold_goods::{
    CnCategory, DiscardReason, DiscardedProductLine, DiscardedQuantity, DisclosingEntity,
    DisclosureScope, FinancialYear, LegalEntityIdentifier, UnsoldGoodsReport, WasteTreatmentSplit,
};

/// A calendar date.
pub(super) fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// A split of the five shares, in the order of Annex I's columns.
pub(super) fn split(
    reuse: u8,
    recycling: u8,
    recovery: u8,
    disposal: u8,
    unknown: u8,
) -> WasteTreatmentSplit {
    WasteTreatmentSplit {
        preparing_for_reuse_pct: reuse,
        recycling_pct: recycling,
        other_recovery_pct: recovery,
        disposal_pct: disposal,
        unknown_pct: unknown,
    }
}

/// A counted, well-formed line: 1200 units, 430 kg, no packaging, point (f) cited,
/// treated 20 / 50 / 20 / 5 / 5.
pub(super) fn line() -> DiscardedProductLine {
    DiscardedProductLine {
        cn_categories: vec![CnCategory::parse("6203").expect("valid heading")],
        description: "Men's suits, ensembles, jackets and trousers".to_owned(),
        units_discarded: DiscardedQuantity::measured(1_200),
        weight_kg: DiscardedQuantity::measured(430),
        packaging_included: false,
        reason: Some(DiscardReason::DamagedOrContaminated),
        reason_detail: None,
        treatment: split(20, 50, 20, 5, 5),
    }
}

/// A standalone disclosure of one line, for a financial year that does not start
/// in January, with an EUID.
pub(super) fn report() -> UnsoldGoodsReport {
    UnsoldGoodsReport {
        entity: DisclosingEntity {
            name: "Example Retail Group SA".to_owned(),
            identifier: LegalEntityIdentifier::Euid {
                value: "LUB123456789".to_owned(),
            },
            scope: DisclosureScope::Standalone,
        },
        financial_year: FinancialYear {
            start: date(2027, 4, 1),
            end: date(2028, 3, 31),
        },
        lines: vec![line()],
        measures_taken: "Introduced pre-season demand forecasting.".to_owned(),
        measures_planned: "Extending the donation window to twelve weeks.".to_owned(),
    }
}
