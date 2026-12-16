//! A list of due diligence assurances is never empty and never holds a reference twice, on
//! construction and on read, and a self-discharge rate carries its unit.

use serde_json::json;

use super::super::*;
use crate::test_support::sample_document;

#[test]
fn two_different_references_are_kept_in_order() {
    let list = DueDiligenceAssurances::new(vec![sample_document("b"), sample_document("a")])
        .expect("two different references");
    let urls: Vec<&str> = list.as_slice().iter().map(|d| d.url()).collect();
    assert_eq!(
        urls,
        [
            "https://example.invalid/docs/b.pdf",
            "https://example.invalid/docs/a.pdf"
        ]
    );
}

#[test]
fn a_repeated_reference_is_refused_with_its_position() {
    let refusal = DueDiligenceAssurances::new(vec![
        sample_document("a"),
        sample_document("b"),
        sample_document("a"),
    ])
    .expect_err("a reference repeats");
    assert_eq!(refusal, DueDiligenceAssurancesError::Repeated { at: 2 });
}

/// With several repeats the position is the first one's, found in list order, and a long list
/// is judged in one pass.
#[test]
fn the_first_repeat_is_named_when_several_repeat() {
    let refusal = DueDiligenceAssurances::new(vec![
        sample_document("a"),
        sample_document("b"),
        sample_document("b"),
        sample_document("a"),
    ])
    .expect_err("two references repeat");
    assert_eq!(refusal, DueDiligenceAssurancesError::Repeated { at: 2 });

    let distinct: Vec<_> = (0..2_000)
        .map(|n| sample_document(&format!("doc-{n}")))
        .collect();
    assert_eq!(
        DueDiligenceAssurances::new(distinct)
            .expect("all distinct")
            .as_slice()
            .len(),
        2_000
    );
}

#[test]
fn an_empty_list_is_refused() {
    let refusal = DueDiligenceAssurances::new(Vec::new()).expect_err("an empty list");
    assert_eq!(refusal, DueDiligenceAssurancesError::Empty);
}

/// The same link under another media type or title is another reference, as the schema's
/// `uniqueItems` compares whole objects.
#[test]
fn references_that_differ_in_any_member_are_distinct() {
    let url = "https://example.invalid/docs/a.pdf";
    let one = crate::document::DocumentReference::new(url, "application/pdf", None, None).unwrap();
    let other_type = crate::document::DocumentReference::new(url, "text/html", None, None).unwrap();
    let titled =
        crate::document::DocumentReference::new(url, "application/pdf", Some("A".into()), None)
            .unwrap();
    assert!(DueDiligenceAssurances::new(vec![one, other_type, titled]).is_ok());
}

#[test]
fn reading_refuses_what_construction_refuses_and_nothing_else() {
    let reference = |name: &str| json!({ "url": format!("https://example.invalid/{name}"), "mediaType": "application/pdf" });
    assert!(serde_json::from_value::<DueDiligenceAssurances>(json!([])).is_err());
    assert!(
        serde_json::from_value::<DueDiligenceAssurances>(json!([reference("a"), reference("a")]))
            .is_err()
    );
    assert!(
        serde_json::from_value::<DueDiligenceAssurances>(json!([reference("a"), reference("b")]))
            .is_ok()
    );
    // A member that is not a valid reference refuses the list, as it refuses a lone reference.
    assert!(
        serde_json::from_value::<DueDiligenceAssurances>(json!([
            { "url": "ftp://example.invalid/a", "mediaType": "application/pdf" }
        ]))
        .is_err()
    );
}

#[test]
fn a_list_is_written_as_the_array_it_was_read_from() {
    let wire = json!([
        { "url": "https://example.invalid/a", "mediaType": "application/pdf", "title": "A" },
        { "url": "https://example.invalid/b", "mediaType": "text/html" }
    ]);
    let list: DueDiligenceAssurances = serde_json::from_value(wire.clone()).expect("reads");
    assert_eq!(serde_json::to_value(&list).expect("writes"), wire);
}

#[test]
fn a_rate_is_written_with_the_unit_it_was_stated_in() {
    let rate = SelfDischargeRate::new(1.2, SelfDischargeUnit::PercentPerMonth);
    let wire = serde_json::to_value(rate).expect("writes");
    assert_eq!(wire, json!({ "value": 1.2, "unit": "percentPerMonth" }));
    let yearly: SelfDischargeRate =
        serde_json::from_value(json!({ "value": 14.0, "unit": "percentPerYear" })).expect("reads");
    assert_eq!(yearly.unit, SelfDischargeUnit::PercentPerYear);
    // The unit is required, as a rate with none states nothing.
    assert!(serde_json::from_value::<SelfDischargeRate>(json!({ "value": 14.0 })).is_err());
}
