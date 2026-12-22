//! The carbon footprint declaration reads and writes the members Art. 7 lists, once each.

use serde_json::json;

use super::super::*;
use crate::identifier::{ActorIdentifier, Gln, GlnAi};
use crate::test_support::sample_carbon_footprint_declaration;

#[test]
fn a_declaration_is_written_under_the_keys_of_the_schema() {
    let wire = serde_json::to_value(sample_carbon_footprint_declaration()).expect("writes");
    let object = wire.as_object().expect("an object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "backgroundDatabase",
            "carbonFootprintKgCo2ePerKwh",
            "euDeclarationOfConformityNumber",
            "lifeCycleStagesKgCo2ePerKwh",
            "manufacturingPlantIdentifier",
            "performanceClass",
            "performanceClassRulesetId",
            "performanceClassRulesetVersion",
            "publicStudyDocument",
            "review",
        ]
    );
    assert_eq!(
        wire["lifeCycleStagesKgCo2ePerKwh"],
        json!({
            "rawMaterialAcquisitionAndPreProcessing": 30.1,
            "mainProductProduction": 15.0,
            "distribution": 2.3,
            "endOfLifeAndRecycling": 5.0
        })
    );
    assert_eq!(wire["review"]["reviewType"], "accreditedThirdPartyReview");
    assert_eq!(wire["review"]["reviewDate"], "2026-11-30");
    assert_eq!(
        wire["manufacturingPlantIdentifier"],
        json!({ "scheme": "gs1", "ai": "414", "gln": "4012345000009" })
    );
}

#[test]
fn what_is_written_reads_back_the_same() {
    let declaration = sample_carbon_footprint_declaration();
    let wire = serde_json::to_value(&declaration).expect("writes");
    let back: CarbonFootprintDeclaration = serde_json::from_value(wire).expect("reads");
    assert_eq!(back, declaration);
}

/// Nothing is stated, so nothing is written: every member is optional, and an empty
/// declaration is the empty object.
#[test]
fn an_empty_declaration_is_the_empty_object() {
    assert_eq!(
        serde_json::to_value(CarbonFootprintDeclaration::default()).expect("writes"),
        json!({})
    );
    let read: CarbonFootprintDeclaration = serde_json::from_value(json!({})).expect("reads");
    assert_eq!(read, CarbonFootprintDeclaration::default());
}

/// A stage is stated once because it is a member and not an entry of a list, and a stage
/// the declaration does not cover is simply absent. The use phase has no member.
#[test]
fn a_stage_is_one_member_and_the_use_phase_has_none() {
    let stages: CarbonFootprintByStage =
        serde_json::from_value(json!({ "distribution": 2.3 })).expect("reads");
    assert_eq!(stages.distribution, Some(2.3));
    assert_eq!(stages.main_product_production, None);
    assert_eq!(
        serde_json::to_value(stages).expect("writes"),
        json!({ "distribution": 2.3 })
    );
}

#[test]
fn the_kind_of_review_is_the_closed_list_of_six() {
    for (wire, kind) in [
        (
            "accreditedThirdPartyReview",
            CarbonFootprintReviewType::AccreditedThirdPartyReview,
        ),
        (
            "dependentInternalReview",
            CarbonFootprintReviewType::DependentInternalReview,
        ),
        (
            "independentExternalReview",
            CarbonFootprintReviewType::IndependentExternalReview,
        ),
        (
            "independentInternalReview",
            CarbonFootprintReviewType::IndependentInternalReview,
        ),
        (
            "independentReviewPanel",
            CarbonFootprintReviewType::IndependentReviewPanel,
        ),
        ("notReviewed", CarbonFootprintReviewType::NotReviewed),
    ] {
        let read: CarbonFootprintReviewType = serde_json::from_value(json!(wire)).expect("reads");
        assert_eq!(read, kind);
        assert_eq!(serde_json::to_value(kind).expect("writes"), json!(wire));
    }
    for refused in ["independentReview", "NotReviewed", "", "accredited"] {
        assert!(
            serde_json::from_value::<CarbonFootprintReviewType>(json!(refused)).is_err(),
            "{refused:?}"
        );
    }
}

/// The plant is named by the identifier type a facility already uses, by value, and a
/// legal-entity LEI is as good a name as a GLN.
#[test]
fn the_plant_is_named_by_the_identifier_a_facility_uses() {
    let by_gln = ActorIdentifier::gs1(GlnAi::Location, Gln::parse("4012345000009").unwrap());
    let by_lei = ActorIdentifier::iso6523(crate::identifier::Icd::lei(), "529900T8BM49AURSDO55")
        .expect("an LEI");
    for plant in [by_gln, by_lei] {
        let declaration = CarbonFootprintDeclaration {
            manufacturing_plant_identifier: Some(plant.clone()),
            ..CarbonFootprintDeclaration::default()
        };
        let back: CarbonFootprintDeclaration =
            serde_json::from_value(serde_json::to_value(&declaration).expect("writes"))
                .expect("reads");
        assert_eq!(back.manufacturing_plant_identifier, Some(plant));
    }
}

/// The class is the label of the delegated act, and the type that holds it refuses what the
/// legacy key refuses.
#[test]
fn the_performance_class_is_refused_blank_and_over_eight_characters() {
    for (label, accepted) in [
        ("B", true),
        ("A+", true),
        ("ABCDEFGH", true),
        ("ABCDEFGHI", false),
        ("", false),
        (" ", false),
    ] {
        let read = serde_json::from_value::<CarbonFootprintDeclaration>(
            json!({ "performanceClass": label }),
        );
        assert_eq!(read.is_ok(), accepted, "{label:?}");
    }
}
