//! The lines of a year that cite a derogation whose documentation is not all held.

use crate::identifier::DeclaredCommodityCode;
use crate::unsold_goods::EvidenceKind::*;
use crate::unsold_goods::{
    DiscardReason, DiscardRecord, EnterpriseSize, EvidenceKind, LineDescriptions, MissingDocuments,
    UndocumentedDerogation, aggregate, derogation_evidence, derogations_missing_documents,
};

use super::common::*;

/// Everything a sample record needs but the Art. 3 documentation: the delivery
/// documentation and the statement on treatment.
const BASE: [EvidenceKind; 2] = [DeliveryDocumentation, TreatmentStatement];

/// Everything the sample record (point (f)) needs.
const COMPLETE: [EvidenceKind; 3] = [DeliveryDocumentation, TreatmentStatement, InspectionRecord];

/// The view of a year of records for a large operator, with no wording supplied.
fn view(records: &[DiscardRecord], held: &[&[EvidenceKind]]) -> Vec<UndocumentedDerogation> {
    derogations_missing_documents(
        records,
        held,
        &year(),
        EnterpriseSize::Large,
        &LineDescriptions::new(),
    )
}

/// The indices of the records a line lists.
fn indices(gap: &UndocumentedDerogation) -> Vec<usize> {
    gap.records.iter().map(|r| r.index).collect()
}

/// Annex III: a derogation is presumed applicable when its documentation is made
/// available and complies with the act's requirements. The view checks only which
/// document kinds a record holds. A line citing a derogation whose record holds none
/// of its documentation is listed, with what is missing.
#[test]
fn a_line_citing_a_derogation_is_listed_when_a_record_lacks_its_documents() {
    let gaps = view(&[record()], &[&BASE]);

    assert_eq!(gaps.len(), 1);
    assert_eq!(
        gaps[0].line.reason,
        Some(DiscardReason::DamagedOrContaminated)
    );
    assert_eq!(
        gaps[0].records,
        [MissingDocuments {
            index: 0,
            missing: derogation_evidence(DiscardReason::DamagedOrContaminated),
        }]
    );
}

/// With every Art. 3 document held, nothing is listed.
#[test]
fn the_view_is_empty_when_nothing_is_missing() {
    assert!(view(&[record(), record()], &[&COMPLETE, &COMPLETE]).is_empty());
}

/// A year with no records has no lines to list.
#[test]
fn the_view_is_empty_for_a_year_with_no_records() {
    assert!(view(&[], &[] as &[&[EvidenceKind]]).is_empty());
}

/// The line is listed once, and names only the records that lack documents: a record
/// of the same line that holds everything is not one of them.
#[test]
fn a_line_lists_only_the_records_that_lack_documents() {
    let records = [record(), record(), record()];
    let gaps = view(&records, &[&BASE, &COMPLETE, &BASE]);

    assert_eq!(gaps.len(), 1);
    assert_eq!(indices(&gaps[0]), [0, 2]);
    // The line is the year's, from all three records.
    assert_eq!(gaps[0].line.units_discarded.value, 360);
}

/// Art. 3's list is the view's only subject. A record holding all of its derogation's
/// documents but not the delivery documentation (Art. 4) is not listed.
#[test]
fn a_missing_delivery_document_does_not_list_a_line() {
    assert!(view(&[record()], &[&[InspectionRecord]]).is_empty());
}

/// A discard that cites no derogation has no Art. 3 documentation to lack, whatever
/// it holds.
#[test]
fn a_discard_citing_no_derogation_is_never_listed() {
    let without = DiscardRecord {
        reason: None,
        ..record()
    };
    assert!(view(&[without], &[&[]]).is_empty());
}

/// Art. 3(d) needs a licence and a justification. With the licence held, only the
/// justification is reported.
#[test]
fn only_the_art_3_requirements_still_unmet_are_reported() {
    let licensed = DiscardRecord {
        reason: Some(DiscardReason::LicensedPeriodExpired),
        ..record()
    };
    let held = [BASE[0], BASE[1], IpLicenceOrContract];
    let gaps = view(&[licensed], &[&held]);

    let missing: Vec<_> = gaps[0].records[0]
        .missing
        .iter()
        .map(|r| r.any_of.clone())
        .collect();
    assert_eq!(missing, [vec![DestructionJustification]]);
}

/// A line is what `aggregate` makes of records sharing a derogation, categories,
/// label and packaging answer, so records that differ in any of the four are
/// different lines of the view, and each is the line the table carries.
#[test]
fn lines_are_keyed_as_aggregate_keys_them() {
    let labelled = DiscardRecord {
        reason_label: Some("Water damage".to_owned()),
        ..record()
    };
    let packaged = DiscardRecord {
        packaging_included: true,
        ..record()
    };
    let other_category = DiscardRecord {
        cn_codes: vec![DeclaredCommodityCode::new("64029990")],
        ..record()
    };
    let other_reason = DiscardRecord {
        reason: Some(DiscardReason::DefectiveBeyondRepair),
        ..record()
    };
    let records = [
        record(),
        labelled,
        packaged,
        other_category,
        other_reason,
        // Shares the first record's line.
        record(),
    ];
    let held: Vec<&[EvidenceKind]> = records.iter().map(|_| &BASE[..]).collect();

    let gaps = view(&records, &held);
    let table = aggregate(&records, &year(), &LineDescriptions::new()).lines;

    assert_eq!(gaps.len(), 5, "five keys, six records");
    assert_eq!(
        gaps.iter().map(|g| &g.line).collect::<Vec<_>>(),
        table.iter().collect::<Vec<_>>(),
        "the same lines, in the table's order"
    );
    let first = gaps
        .iter()
        .find(|g| indices(g).contains(&0))
        .expect("the first record's line");
    assert_eq!(indices(first), [0, 5]);
}

/// The lines carry the discloser's wording, as the table does.
#[test]
fn the_lines_carry_the_disclosers_wording() {
    let mut descriptions = LineDescriptions::new();
    descriptions.insert(vec![category("62")], "Men's trousers".to_owned());

    let gaps = derogations_missing_documents(
        &[record()],
        &[BASE],
        &year(),
        EnterpriseSize::Large,
        &descriptions,
    );
    assert_eq!(gaps[0].line.description, "Men's trousers");
}

/// An operator outside Arts. 24(1) and 25(1) is required to show nothing, so no line
/// of its year is listed, whatever it holds.
#[test]
fn an_exempt_operator_has_no_line_listed() {
    for size in [
        EnterpriseSize::Micro,
        EnterpriseSize::Small,
        EnterpriseSize::Medium,
    ] {
        let gaps = derogations_missing_documents(
            &[record()],
            &[[] as [EvidenceKind; 0]],
            &year(),
            size,
            &LineDescriptions::new(),
        );
        assert!(gaps.is_empty(), "{size:?}");
    }
}

/// A record from another year is no line of this one, so it is not listed.
#[test]
fn a_record_outside_the_year_is_not_listed() {
    let last_year = DiscardRecord {
        discarded_on: date(2026, 12, 31),
        ..record()
    };
    assert!(view(&[last_year], &[&BASE]).is_empty());
}

/// A record `aggregate` leaves out (here, one with no weight) is in no line.
#[test]
fn a_record_the_aggregation_leaves_out_is_not_listed() {
    let weightless = DiscardRecord {
        weight: crate::unsold_goods::DiscardedWeight::measured(0),
        ..record()
    };
    assert!(view(&[weightless], &[&BASE]).is_empty());
}

/// A record with no entry in `held` holds nothing, so it is listed: a short list
/// reports more gaps, never fewer.
#[test]
fn a_record_with_no_held_entry_holds_nothing() {
    let gaps = view(&[record(), record()], &[&COMPLETE]);

    assert_eq!(gaps.len(), 1);
    assert_eq!(indices(&gaps[0]), [1]);
}

/// Records whose labels differ only by whitespace, or that have an empty or no label,
/// make the same line in `aggregate` and in the view, so the view lists each record
/// in the line `aggregate` files it under.
#[test]
fn labels_differing_only_in_whitespace_share_a_line_in_both_views() {
    let labelled = |label: Option<&str>| DiscardRecord {
        reason_label: label.map(str::to_owned),
        ..record()
    };
    let records = [
        labelled(None),
        labelled(Some("")),
        labelled(Some("   ")),
        labelled(Some("Water damage")),
        labelled(Some("  Water damage\t")),
    ];
    let held: Vec<&[EvidenceKind]> = records.iter().map(|_| &BASE[..]).collect();

    let gaps = view(&records, &held);
    let table = aggregate(&records, &year(), &LineDescriptions::new()).lines;

    assert_eq!(table.len(), 2, "no label, and the label `Water damage`");
    assert_eq!(
        gaps.iter().map(|g| &g.line).collect::<Vec<_>>(),
        table.iter().collect::<Vec<_>>(),
        "the same lines, in the table's order"
    );
    assert_eq!(indices(&gaps[0]), [0, 1, 2]);
    assert_eq!(indices(&gaps[1]), [3, 4]);
}
