//! What the module computes, as JSON: the member names, and that it reads back.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::unsold_goods::{
    Aggregation, CitedDocument, DeliveryComparison, DeliveryFigure, DiscardRecord, DisclosedTotals,
    FigureComparison, LineDescriptions, aggregate, compare_deliveries,
};

use super::common::*;

/// `value` is written as `expected` and reads back as itself.
fn is_written_as<T>(value: &T, expected: Value)
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let written = serde_json::to_value(value).unwrap();
    assert_eq!(written, expected);
    assert_eq!(&serde_json::from_value::<T>(written).unwrap(), value);
}

#[test]
fn an_aggregation_carries_its_lines_and_what_it_left_out() {
    let late = DiscardRecord {
        discarded_on: date(2028, 1, 1),
        ..record()
    };
    let aggregation: Aggregation = aggregate(&[record(), late], &year(), &LineDescriptions::new());
    let line = serde_json::to_value(&aggregation.lines[0]).unwrap();
    is_written_as(
        &aggregation,
        json!({
            "lines": [line],
            "excluded": [{ "index": 1, "why": "outsideFinancialYear" }],
        }),
    );
}

#[test]
fn disclosed_totals_name_the_unit_of_the_weight() {
    is_written_as(
        &DisclosedTotals {
            units: 1200,
            weight_kg: 430,
        },
        json!({ "units": 1200, "weightKg": 430 }),
    );
}

/// The answers go out beside the figures, so a reader does not redo the 10 % rule.
#[test]
fn a_figure_comparison_carries_its_answers() {
    is_written_as(
        &FigureComparison {
            disclosed: 100,
            documented: 75,
            documents: 2,
        },
        json!({
            "disclosed": 100,
            "documented": 75,
            "documents": 2,
            "difference": 25,
            "share": 0.25,
            "isWithinTolerance": false,
        }),
    );
}

/// No share can be taken of a disclosed zero, so none is written.
#[test]
fn a_share_of_nothing_is_absent() {
    is_written_as(
        &FigureComparison {
            disclosed: 0,
            documented: 0,
            documents: 1,
        },
        json!({
            "disclosed": 0,
            "documented": 0,
            "documents": 1,
            "difference": 0,
            "isWithinTolerance": true,
        }),
    );
}

/// An answer that was altered on the way does not come back in: it is worked out from
/// the figures again.
#[test]
fn an_altered_answer_is_not_read() {
    let read: FigureComparison = serde_json::from_value(json!({
        "disclosed": 100,
        "documented": 10,
        "documents": 1,
        "difference": 0,
        "share": 0.0,
        "isWithinTolerance": true,
    }))
    .unwrap();
    assert_eq!(read.difference(), 90);
    assert!(!read.is_within_tolerance());
}

/// A figure no document states is absent, not zero, and reads back as absent.
#[test]
fn a_delivery_comparison_leaves_out_a_figure_no_document_states() {
    let cited = |id: &str, units| CitedDocument {
        id: id.to_owned(),
        figure: DeliveryFigure { units, grams: None },
    };
    let comparison: DeliveryComparison = compare_deliveries(
        DisclosedTotals {
            units: 100,
            weight_kg: 5,
        },
        &[
            cited("a", Some(100)),
            cited("a", Some(90)),
            cited("b", None),
        ],
    );
    is_written_as(
        &comparison,
        json!({
            "documents": 2,
            "withoutFigure": 1,
            "units": {
                "disclosed": 100,
                "documented": 100,
                "documents": 1,
                "difference": 0,
                "share": 0.0,
                "isWithinTolerance": true,
            },
            "conflictingDocuments": ["a"],
        }),
    );
}
