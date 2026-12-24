//! A record of discarded goods, and a year's disclosure of them.

/// A minimal, well-formed unsold-goods disclosure.
///
/// One line, a treatment split totalling 100, and a CN heading outside Annex II
/// so the depth lint stays quiet — tests that want a finding should reach in and
/// break one thing rather than build a whole second fixture.
pub(crate) fn sample_unsold_goods_report() -> crate::unsold_goods::UnsoldGoodsReport {
    use crate::unsold_goods::*;
    use chrono::NaiveDate;

    UnsoldGoodsReport {
        entity: DisclosingEntity {
            name: "Example Retail Group SA".to_owned(),
            identifier: LegalEntityIdentifier::Euid {
                value: "LUB123456789".to_owned(),
            },
            scope: DisclosureScope::Standalone,
        },
        financial_year: FinancialYear {
            start: NaiveDate::from_ymd_opt(2027, 1, 1).expect("valid date"),
            end: NaiveDate::from_ymd_opt(2027, 12, 31).expect("valid date"),
        },
        lines: vec![DiscardedProductLine {
            cn_categories: vec![CnCategory::parse("6203").expect("valid CN heading")],
            description: "Men's suits, ensembles, jackets and trousers".to_owned(),
            units_discarded: DiscardedQuantity::measured(1_200),
            weight_kg: DiscardedQuantity::estimated(430),
            packaging_included: false,
            reason: Some(DiscardReason::DamagedOrContaminated),
            reason_detail: None,
            treatment: WasteTreatmentSplit {
                preparing_for_reuse_pct: 20,
                recycling_pct: 50,
                other_recovery_pct: 20,
                disposal_pct: 5,
                unknown_pct: 5,
            },
        }],
        measures_taken: "Introduced pre-season demand forecasting across all lines.".to_owned(),
        measures_planned: "Extending the donation offer window to twelve weeks.".to_owned(),
    }
}

/// A minimal, well-formed discard of apparel for a derogation.
///
/// 120 units weighing 36 kg, recycled, with point (f) relied on. Tests reach in
/// and change the one thing they are about.
pub(crate) fn sample_discard_record() -> crate::unsold_goods::DiscardRecord {
    use crate::identifier::DeclaredCommodityCode;
    use crate::unsold_goods::{DiscardReason, DiscardedQuantity};
    use crate::unsold_goods::{
        DiscardRecord, DiscardedWeight, ReceivingOperator, WasteTreatmentOperation,
    };
    use chrono::NaiveDate;

    DiscardRecord {
        discarded_on: NaiveDate::from_ymd_opt(2027, 3, 14).expect("valid date"),
        cn_codes: vec![DeclaredCommodityCode::new("62034231")],
        description: "Men's cotton trousers".to_owned(),
        units: DiscardedQuantity::measured(120),
        weight: DiscardedWeight::measured(36_000),
        packaging_included: false,
        reason: Some(DiscardReason::DamagedOrContaminated),
        reason_label: None,
        treatment: WasteTreatmentOperation::Recycling,
        receiver: ReceivingOperator {
            name: "Example Recovery BV".to_owned(),
            identifier: None,
        },
    }
}
