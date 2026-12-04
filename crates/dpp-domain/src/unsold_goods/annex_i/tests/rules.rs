//! Each formatting rule, on its own.

use super::common::*;
use crate::unsold_goods::annex_i::{
    format_cn_codes, format_date, format_packaging, format_percentage, format_quantity,
    format_reason, format_total_destruction, format_whole_number,
};
use crate::unsold_goods::{CnCategory, DiscardReason, DiscardedQuantity};

/// Section 2: "The format of the numbers shall not include separators".
#[test]
fn a_whole_number_has_no_separators() {
    assert_eq!(format_whole_number(0), "0");
    assert_eq!(format_whole_number(1_234_567), "1234567");
}

/// Notes (f) and (g): `±` accompanies an estimate; and the quantity agrees with
/// the `Display` the type already has.
#[test]
fn a_quantity_is_marked_with_plus_minus_only_when_estimated() {
    assert_eq!(format_quantity(DiscardedQuantity::estimated(430)), "±430");
    assert_eq!(format_quantity(DiscardedQuantity::measured(1_200)), "1200");
    for q in [
        DiscardedQuantity::estimated(9),
        DiscardedQuantity::measured(9),
    ] {
        assert_eq!(format_quantity(q), q.to_string());
    }
}

/// Section 2: dates are dd/mm/yyyy, with day and month in two digits.
#[test]
fn a_date_is_day_month_year_in_two_two_four_digits() {
    assert_eq!(format_date(date(2027, 4, 5)), "05/04/2027");
    assert_eq!(format_date(date(2028, 12, 31)), "31/12/2028");
}

/// Section 2, the packaging column: Yes or No.
#[test]
fn packaging_is_yes_or_no() {
    assert_eq!(format_packaging(true), "Yes");
    assert_eq!(format_packaging(false), "No");
}

/// Section 2, the "(in %)" columns: a whole number and the percent sign.
#[test]
fn a_percentage_is_a_whole_number_and_a_percent_sign() {
    assert_eq!(format_percentage(0), "0%");
    assert_eq!(format_percentage(100), "100%");
}

/// Note (i): "Destruction is the sum of recycling, other recovery and disposal."
/// The cell is derived from the three shares: preparing for reuse and unknown are
/// left out of it, and a malformed split's sum is written as it is, not wrapped.
#[test]
fn total_destruction_is_derived_from_recycling_other_recovery_and_disposal() {
    assert_eq!(format_total_destruction(&split(20, 50, 20, 5, 5)), "75%");
    assert_eq!(format_total_destruction(&split(40, 10, 10, 10, 30)), "30%");
    assert_eq!(
        format_total_destruction(&split(0, 200, 200, 200, 0)),
        "600%"
    );
}

/// Notes (d) and (f): the CN codes of a line, one or several.
#[test]
fn cn_codes_are_listed_in_order() {
    let codes = |s: &[&str]| -> Vec<CnCategory> {
        s.iter().map(|c| CnCategory::parse(c).unwrap()).collect()
    };
    assert_eq!(format_cn_codes(&codes(&["62"])), "62");
    assert_eq!(format_cn_codes(&codes(&["8467", "8207"])), "8467, 8207");
    assert_eq!(format_cn_codes(&[]), "");
}

/// Note (h): the reason refers to the point of Del. Reg. (EU) 2026/296 Art. 2 it
/// cites, and a more detailed explanation may follow it.
#[test]
fn a_reason_cell_cites_the_point_then_gives_the_detail() {
    assert_eq!(
        format_reason(
            Some(DiscardReason::DangerousProduct),
            Some("Recall 12/2027")
        ),
        "Delegated Regulation (EU) 2026/296, Article 2, point (a): Recall 12/2027"
    );
    assert_eq!(
        format_reason(Some(DiscardReason::ReusedButNoRecipientFound), None),
        "Delegated Regulation (EU) 2026/296, Article 2, point (j)"
    );
}

/// Note (h) asks for the reference only "where applicable": a line with no point
/// does not claim a derogation, so its cell is its detail alone, or empty.
#[test]
fn a_reason_cell_without_a_point_is_the_detail_alone() {
    assert_eq!(
        format_reason(None, Some("Past its shelf life")),
        "Past its shelf life"
    );
    assert_eq!(format_reason(None, Some("   ")), "");
    assert_eq!(format_reason(None, None), "");
    assert_eq!(
        format_reason(Some(DiscardReason::DamagedOrContaminated), Some("  ")),
        "Delegated Regulation (EU) 2026/296, Article 2, point (f)"
    );
}

/// Every point Art. 2 lists, (a) to (j), is cited by its own letter.
#[test]
fn every_article_2_point_is_cited_by_its_letter() {
    for reason in DiscardReason::ALL {
        let cell = format_reason(Some(*reason), None);
        assert!(
            cell.ends_with(&format!("point ({})", reason.article_2_point())),
            "{cell}"
        );
    }
}
