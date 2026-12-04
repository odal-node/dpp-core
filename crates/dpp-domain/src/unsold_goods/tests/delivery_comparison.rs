//! A year's delivery documents against the totals a disclosure states.

use crate::unsold_goods::{
    CitedDocument, DeliveryComparison, DeliveryFigure, DisclosedTotals, FigureComparison,
    LineDescriptions, TOLERANCE_PERCENT, aggregate, compare_deliveries,
};

use super::common::*;

/// A document with the id it is cited under, stating units and/or grams.
fn doc(id: &str, units: Option<u64>, grams: Option<u64>) -> CitedDocument {
    CitedDocument {
        id: id.to_owned(),
        figure: DeliveryFigure { units, grams },
    }
}

/// A disclosure of `units` units weighing `weight_kg` kilogrammes.
fn totals(units: u64, weight_kg: u64) -> DisclosedTotals {
    DisclosedTotals { units, weight_kg }
}

/// A figure comparison of `documented` against `disclosed`.
fn figure(disclosed: u64, documented: u64) -> FigureComparison {
    FigureComparison {
        disclosed,
        documented,
        documents: 1,
    }
}

/// The units comparison of `compare_deliveries`, which must be there.
fn units_of(comparison: &DeliveryComparison) -> FigureComparison {
    comparison.units.expect("a units comparison")
}

/// Annex III: "less than 10 %" of the disclosed number is compliant.
#[test]
fn a_tolerance_of_ten_percent() {
    assert_eq!(TOLERANCE_PERCENT, 10);
}

/// 9 % off the disclosed figure is under 10 %.
#[test]
fn a_difference_under_ten_percent_is_within_tolerance() {
    let nine_percent = figure(100, 91);
    assert_eq!(nine_percent.difference(), 9);
    assert!(nine_percent.is_within_tolerance());
}

/// The act says "less than 10 %", so a difference of exactly 10 % is not under it.
#[test]
fn a_difference_of_exactly_ten_percent_is_outside_tolerance() {
    assert!(!figure(100, 90).is_within_tolerance());
    assert!(!figure(100, 110).is_within_tolerance());
}

/// A difference over 10 % is outside, and is a finding the comparison reports, not
/// a refusal.
#[test]
fn a_difference_over_ten_percent_is_reported_not_refused() {
    let comparison = compare_deliveries(totals(100, 0), &[doc("a", Some(60), None)]);

    let units = units_of(&comparison);
    assert_eq!(units.difference(), 40);
    assert!(!units.is_within_tolerance());
}

/// Annex III speaks of "the difference" with no direction: documents showing more
/// than was disclosed are judged as documents showing less.
#[test]
fn more_documented_than_disclosed_is_judged_like_less() {
    assert!(figure(100, 109).is_within_tolerance());
    assert!(!figure(100, 111).is_within_tolerance());
    assert!(figure(100, 91).is_within_tolerance());
    assert!(!figure(100, 89).is_within_tolerance());
}

/// The share is a fraction of the disclosed figure, not of the documented one.
#[test]
fn the_share_is_taken_of_the_disclosed_figure() {
    assert_eq!(figure(200, 150).share(), Some(0.25));
    assert_eq!(figure(100, 150).share(), Some(0.5));
}

/// Nothing disclosed leaves no share to take: only a documented zero matches it.
#[test]
fn a_disclosed_zero_is_matched_only_by_a_documented_zero() {
    assert_eq!(figure(0, 0).share(), None);
    assert!(figure(0, 0).is_within_tolerance());
    assert_eq!(figure(0, 5).share(), None);
    assert!(!figure(0, 5).is_within_tolerance());
}

/// The act is ambiguous about weight, so both are reported and each is judged on its
/// own: units can be within tolerance while the weight is not.
#[test]
fn units_and_weight_are_reported_and_judged_separately() {
    let comparison = compare_deliveries(
        totals(1_000, 500),
        &[
            doc("a", Some(980), Some(300_000)),
            doc("b", Some(10), Some(100_000)),
        ],
    );

    let units = units_of(&comparison);
    assert_eq!((units.disclosed, units.documented), (1_000, 990));
    assert!(units.is_within_tolerance());

    let weight = comparison.weight.expect("a weight comparison");
    assert_eq!((weight.disclosed, weight.documented), (500_000, 400_000));
    assert!(!weight.is_within_tolerance());
}

/// A disclosed weight is in whole kilogrammes and a document's in grams: the weight is
/// compared in grams, unrounded.
#[test]
fn a_weight_is_compared_in_grams_against_the_disclosed_kilogrammes() {
    let comparison = compare_deliveries(totals(0, 36), &[doc("a", None, Some(32_400))]);
    let weight = comparison.weight.expect("a weight comparison");

    assert_eq!(weight.disclosed, 36_000);
    assert_eq!(weight.difference(), 3_600);
    assert!(!weight.is_within_tolerance(), "exactly 10 %");

    let nearer = compare_deliveries(totals(0, 36), &[doc("a", None, Some(32_401))]);
    assert!(
        nearer
            .weight
            .expect("a weight comparison")
            .is_within_tolerance()
    );
}

/// One delivery note can be cited by several records. It is one document.
#[test]
fn a_document_cited_by_several_records_is_counted_once() {
    let note = doc("sha256:aa", Some(120), Some(36_000));
    let comparison = compare_deliveries(
        totals(120, 36),
        &[
            note.clone(),
            note.clone(),
            note,
            doc("sha256:bb", Some(0), None),
        ],
    );

    assert_eq!(comparison.documents, 2);
    let units = units_of(&comparison);
    assert_eq!(units.documented, 120);
    assert_eq!(units.documents, 2);
    assert_eq!(comparison.weight.expect("weight").documented, 36_000);
    assert!(comparison.conflicting_documents.is_empty());
}

/// Two documents are two whenever their identifiers differ at all.
#[test]
fn documents_with_different_ids_are_different_documents() {
    let comparison = compare_deliveries(
        totals(20, 0),
        &[doc("a", Some(10), None), doc("A", Some(10), None)],
    );
    assert_eq!(comparison.documents, 2);
    assert_eq!(units_of(&comparison).documented, 20);
}

/// A document listed twice with figures that disagree is still one document, counted
/// with its first figure, and named so the caller can look at it.
#[test]
fn a_document_given_two_figures_is_counted_once_and_named() {
    let comparison = compare_deliveries(
        totals(100, 0),
        &[
            doc("note-7", Some(100), None),
            doc("note-7", Some(60), None),
            doc("note-9", Some(1), None),
            doc("note-9", Some(2), None),
            doc("note-9", Some(3), None),
        ],
    );

    assert_eq!(comparison.documents, 2);
    assert_eq!(units_of(&comparison).documented, 101);
    assert_eq!(comparison.conflicting_documents, ["note-7", "note-9"]);
}

/// A document that states no figure is counted as such, and adds nothing: it is not
/// a zero.
#[test]
fn documents_stating_no_figure_are_counted_and_not_summed_as_zero() {
    let comparison = compare_deliveries(
        totals(100, 50),
        &[
            doc("a", Some(100), Some(50_000)),
            doc("b", None, None),
            doc("c", None, None),
        ],
    );

    assert_eq!(comparison.documents, 3);
    assert_eq!(comparison.without_figure, 2);
    let units = units_of(&comparison);
    assert_eq!(units.documented, 100);
    assert_eq!(
        units.documents, 1,
        "the two that say nothing are not behind it"
    );
    assert!(units.is_within_tolerance());
}

/// A document that states only a weight is not one that states no figure, and adds
/// nothing to the units: it is not a zero of them.
#[test]
fn a_document_stating_only_a_weight_adds_nothing_to_the_units() {
    let comparison = compare_deliveries(
        totals(100, 10),
        &[doc("a", Some(100), None), doc("b", None, Some(10_000))],
    );

    assert_eq!(comparison.without_figure, 0);
    let units = units_of(&comparison);
    assert_eq!((units.documented, units.documents), (100, 1));
    let weight = comparison.weight.expect("a weight comparison");
    assert_eq!((weight.documented, weight.documents), (10_000, 1));
}

/// A document stating a zero states a figure: it is not one that says nothing.
#[test]
fn a_document_stating_zero_is_not_one_stating_no_figure() {
    let comparison = compare_deliveries(totals(0, 0), &[doc("a", Some(0), None)]);

    assert_eq!(comparison.without_figure, 0);
    assert_eq!(units_of(&comparison).documents, 1);
}

/// With no document stating units there is nothing to compare, which is not a
/// documented total of zero and so not a 100 % difference.
#[test]
fn no_document_stating_units_gives_no_units_comparison() {
    let comparison = compare_deliveries(totals(100, 10), &[doc("a", None, Some(10_000))]);

    assert!(comparison.units.is_none());
    assert!(comparison.weight.is_some());
}

/// A year with no documents compares nothing, and says nothing was given.
#[test]
fn a_year_with_no_documents_compares_nothing() {
    let comparison = compare_deliveries(totals(100, 10), &[]);

    assert_eq!(comparison.documents, 0);
    assert_eq!(comparison.without_figure, 0);
    assert!(comparison.units.is_none());
    assert!(comparison.weight.is_none());
}

/// Figures at the top of the range do not wrap or panic.
#[test]
fn figures_at_the_top_of_the_range_do_not_overflow() {
    let comparison = compare_deliveries(
        totals(u64::MAX, u64::MAX),
        &[
            doc("a", Some(u64::MAX), Some(u64::MAX)),
            doc("b", Some(u64::MAX), Some(1)),
        ],
    );

    assert_eq!(units_of(&comparison).documented, u64::MAX);
    assert_eq!(comparison.weight.expect("weight").disclosed, u64::MAX);
    assert!(units_of(&comparison).is_within_tolerance());
}

/// The disclosed totals are the sums of the lines the table carries.
#[test]
fn disclosed_totals_are_the_sum_of_the_tables_lines() {
    let other_reason = crate::unsold_goods::DiscardRecord {
        reason: Some(crate::unsold_goods::DiscardReason::DefectiveBeyondRepair),
        ..record()
    };
    let lines = aggregate(&[record(), other_reason], &year(), &LineDescriptions::new()).lines;
    assert_eq!(lines.len(), 2);

    assert_eq!(
        DisclosedTotals::from_lines(&lines),
        DisclosedTotals {
            units: 240,
            weight_kg: 72
        }
    );
    assert_eq!(
        DisclosedTotals::from_lines(&[]),
        DisclosedTotals {
            units: 0,
            weight_kg: 0
        }
    );
}
