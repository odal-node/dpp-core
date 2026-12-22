//! The schema and the Rust types agree on what the carbon footprint declaration holds.
//!
//! Each case is judged twice, by the current battery schema and by the type that reads it.
//! Where the schema refuses a value the type reads (a negative figure, a blank text, a key
//! the type does not know, a scheme the type keeps as it came), the schema is the strict
//! side, which is the safe direction: a document that validates is one the type reads. The
//! one value only the type refuses is pinned by its own test.

#![cfg(not(target_arch = "wasm32"))]

use serde_json::{Value, json};

use super::typed_values::{battery_with, schema_accepts};
use crate::product_group::{BatteryData, CarbonFootprintDeclaration};

/// The declaration holding `member` at `key`, judged by the schema and then read as part of
/// a battery by the type.
fn judged(key: &str, member: &Value) -> (bool, bool) {
    judged_whole(&json!({ key: member }))
}

/// `declaration` as the whole declaration.
fn judged_whole(declaration: &Value) -> (bool, bool) {
    let battery = battery_with("carbonFootprintDeclaration", declaration.clone());
    (
        schema_accepts(&battery),
        serde_json::from_value::<BatteryData>(battery).is_ok(),
    )
}

/// The member of the review.
fn judged_review(key: &str, member: &Value) -> (bool, bool) {
    judged("review", &json!({ key: member }))
}

#[test]
fn the_baseline_declaration_validates_and_reads() {
    let declaration =
        serde_json::to_value(crate::test_support::sample_carbon_footprint_declaration())
            .expect("serialises");
    assert_eq!(judged_whole(&declaration), (true, true));
    assert_eq!(judged_whole(&json!({})), (true, true));
    assert_eq!(judged_whole(&Value::Null), (true, true));
}

/// A footprint per kWh and a figure per stage are numbers that are not negative.
#[test]
fn a_footprint_figure_is_a_number_that_is_not_negative() {
    let stage = |key: &str, value: &Value| json!({ "lifeCycleStagesKgCo2ePerKwh": { key: value } });
    for (value, accepted) in [
        (json!(null), true),
        (json!(0), true),
        (json!(52.4), true),
        (json!(-0.1), false),
        (json!("52"), false),
        (json!(true), false),
    ] {
        let (by_schema, by_type) = judged("carbonFootprintKgCo2ePerKwh", &value);
        assert_eq!(by_schema, accepted, "{value}");
        assert_eq!(by_type, accepted || value.is_number(), "{value}");
        for key in [
            "rawMaterialAcquisitionAndPreProcessing",
            "mainProductProduction",
            "distribution",
            "endOfLifeAndRecycling",
        ] {
            let (by_schema, by_type) = judged_whole(&stage(key, &value));
            assert_eq!(by_schema, accepted, "{key}: {value}");
            assert_eq!(by_type, accepted || value.is_number(), "{key}: {value}");
        }
    }
}

/// The four stages of Annex II point 4 are the only members, so a stage cannot be stated
/// twice and the use phase has no place. The type ignores a key it does not know, as in
/// every other object.
#[test]
fn the_stages_are_four_members_and_no_others() {
    let stages = |members: Value| json!({ "lifeCycleStagesKgCo2ePerKwh": members });
    for (members, accepted) in [
        (json!({}), true),
        (json!({ "distribution": 1.0 }), true),
        (
            json!({
                "rawMaterialAcquisitionAndPreProcessing": 1.0,
                "mainProductProduction": 2.0,
                "distribution": 3.0,
                "endOfLifeAndRecycling": 4.0
            }),
            true,
        ),
        (json!({ "usePhase": 1.0 }), false),
        (json!({ "distribution": 1.0, "usePhase": 1.0 }), false),
        (json!([1.0, 2.0]), false),
        (json!(7), false),
    ] {
        let (by_schema, by_type) = judged_whole(&stages(members.clone()));
        assert_eq!(by_schema, accepted, "{members}");
        if members.is_object() || members.is_null() {
            assert!(by_type, "{members}");
        } else {
            assert!(!by_type, "{members}");
        }
    }
}

/// A number, a text or a link that the declaration holds says something or is absent.
#[test]
fn a_text_member_is_text_that_says_something() {
    for (location, build) in [
        ("euDeclarationOfConformityNumber", None),
        ("backgroundDatabase", None),
        ("performanceClassRulesetId", None),
        ("performanceClassRulesetVersion", None),
        ("verifierName", Some("review")),
    ] {
        for (text, accepted) in [
            (json!(null), true),
            (json!("EU-DOC-2026-0042"), true),
            (json!(" padded "), true),
            (json!(""), false),
            (json!(" "), false),
            (json!("\t\n"), false),
            (json!("\u{a0}"), false),
            (json!(42), false),
        ] {
            let (by_schema, _) = match build {
                Some(parent) => judged(parent, &json!({ location: text.clone() })),
                None => judged(location, &text),
            };
            assert_eq!(by_schema, accepted, "{location}: {text}");
            let (by_schema, by_type) = match build {
                Some(parent) => judged(parent, &json!({ location: text.clone() })),
                None => judged(location, &text),
            };
            assert!(!by_schema || by_type, "{location}: {text}");
        }
    }
    // The two ruleset members are bounded by the schema as the legacy ones are.
    let (by_schema, by_type) = judged("performanceClassRulesetId", &json!("x".repeat(128)));
    assert_eq!((by_schema, by_type), (true, true));
    let (by_schema, by_type) = judged("performanceClassRulesetId", &json!("x".repeat(129)));
    assert!(!by_schema && by_type);
    let (by_schema, by_type) = judged("performanceClassRulesetVersion", &json!("x".repeat(33)));
    assert!(!by_schema && by_type);
}

/// The class label is refused by the schema and by the type for the same values: blank, a
/// control character, and more than eight characters counted as characters and not bytes.
#[test]
fn the_schema_and_the_type_agree_on_what_a_class_label_is() {
    for (label, accepted) in [
        (json!(null), true),
        (json!("B"), true),
        (json!("A+"), true),
        (json!("ABCDEFGH"), true),
        (json!("ÄÖÜÄÖÜÄÖ"), true),
        (json!("A B"), true),
        (json!("ABCDEFGHI"), false),
        (json!("ÄÖÜÄÖÜÄÖÜ"), false),
        (json!(""), false),
        (json!(" "), false),
        (json!("\t"), false),
        (json!("A\u{7}"), false),
        (json!("A\nB"), false),
        (json!("A\u{7f}"), false),
        (json!("A\u{85}"), false),
        (json!("A\u{9f}"), false),
        (json!(7), false),
    ] {
        let (by_schema, by_type) = judged("performanceClass", &label);
        assert_eq!(by_schema, accepted, "{label}");
        assert_eq!(by_type, accepted, "{label}");
    }
}

#[test]
fn the_schema_and_the_type_agree_on_the_kind_and_date_of_a_review() {
    for (kind, accepted) in [
        (json!(null), true),
        (json!("accreditedThirdPartyReview"), true),
        (json!("dependentInternalReview"), true),
        (json!("independentExternalReview"), true),
        (json!("independentInternalReview"), true),
        (json!("independentReviewPanel"), true),
        (json!("notReviewed"), true),
        (json!("independentReview"), false),
        (json!("NotReviewed"), false),
        (json!(""), false),
        (json!(1), false),
    ] {
        let (by_schema, by_type) = judged_review("reviewType", &kind);
        assert_eq!((by_schema, by_type), (accepted, accepted), "{kind}");
    }
    for (date, accepted) in [
        (json!(null), true),
        (json!("2026-11-30"), true),
        (json!("2024-02-29"), true),
        (json!("2026-02-29"), false),
        (json!("2026-11-31"), false),
        (json!("2026-11-30T00:00:00Z"), false),
        (json!("30.11.2026"), false),
        (json!(""), false),
        (json!(20261130), false),
    ] {
        let (by_schema, by_type) = judged_review("reviewDate", &date);
        assert_eq!((by_schema, by_type), (accepted, accepted), "{date}");
    }
}

/// The links are references, as the five document keys are: a locator and a media type, and
/// a title that is text or absent.
#[test]
fn the_schema_and_the_type_agree_on_the_two_links() {
    let link = |url: &str, media: &str, title: Value| json!({ "url": url, "mediaType": media, "title": title });
    for (reference, accepted) in [
        (json!(null), true),
        (
            link("https://example.com/s.pdf", "application/pdf", json!("S")),
            true,
        ),
        (
            link("https://example.com/s.pdf", "application/pdf", json!(null)),
            true,
        ),
        (
            json!({ "url": "https://example.com/s.pdf", "mediaType": "text/html" }),
            true,
        ),
        (
            link("ftp://example.com/s.pdf", "application/pdf", json!(null)),
            false,
        ),
        (
            link("https:///s.pdf", "application/pdf", json!(null)),
            false,
        ),
        (link("https://example.com/s.pdf", "pdf", json!(null)), false),
        (
            link("https://example.com/s.pdf", "application/pdf", json!(" ")),
            false,
        ),
        (json!({ "url": "https://example.com/s.pdf" }), false),
        (json!("https://example.com/s.pdf"), false),
    ] {
        let (by_schema, by_type) = judged("publicStudyDocument", &reference);
        assert_eq!((by_schema, by_type), (accepted, accepted), "{reference}");
        let (by_schema, by_type) = judged_review("reportDocument", &reference);
        assert_eq!((by_schema, by_type), (accepted, accepted), "{reference}");
    }
}

fn plant(members: Value) -> (bool, bool) {
    judged("manufacturingPlantIdentifier", &members)
}

/// A plant is named in one of the two clause 6 schemes the type holds. A scheme or an
/// Application Identifier the type does not hold is read as it came, which the schema, the
/// side that issues, does not accept.
#[test]
fn the_schema_and_the_type_agree_on_what_names_a_plant() {
    for (identifier, accepted) in [
        (
            json!({ "scheme": "icd", "icd": "0199", "value": "529900T8BM49AURSDO55" }),
            true,
        ),
        (
            json!({ "scheme": "icd", "icd": "0060", "value": "081466849" }),
            true,
        ),
        (
            json!({ "scheme": "gs1", "ai": "414", "gln": "4012345000009" }),
            true,
        ),
        (
            json!({ "scheme": "gs1", "ai": "417", "gln": "4012345000009" }),
            true,
        ),
        (
            json!({ "scheme": "icd", "icd": "199", "value": "529900T8BM49AURSDO55" }),
            false,
        ),
        (
            json!({ "scheme": "icd", "icd": "01990", "value": "529900T8BM49AURSDO55" }),
            false,
        ),
        (
            json!({ "scheme": "icd", "icd": "abcd", "value": "529900T8BM49AURSDO55" }),
            false,
        ),
        (json!({ "scheme": "icd", "icd": "0199" }), false),
        (
            json!({ "scheme": "icd", "value": "529900T8BM49AURSDO55" }),
            false,
        ),
        (json!({ "scheme": "gs1", "ai": "414" }), false),
        (json!({ "scheme": "gs1", "gln": "4012345000009" }), false),
        (
            json!({ "scheme": "gs1", "ai": "414", "gln": "401234500000" }),
            false,
        ),
        (
            json!({ "scheme": "gs1", "ai": "414", "gln": "40123450000090" }),
            false,
        ),
        (
            json!({ "scheme": "gs1", "ai": "414", "gln": "40123450000A9" }),
            false,
        ),
        (json!({ "ai": "414", "gln": "4012345000009" }), false),
        (json!(null), false),
        (json!("4012345000009"), false),
    ] {
        let (by_schema, by_type) = plant(identifier.clone());
        assert_eq!(by_schema, accepted, "{identifier}");
        assert!(!by_schema || by_type, "{identifier}");
        if identifier.is_object() && accepted {
            assert!(by_type, "{identifier}");
        }
    }
    // The type is the lenient side where it keeps what it does not hold: a scheme it has not
    // named, an AI it has not listed, a member it does not know, a blank value.
    for identifier in [
        json!({ "scheme": "did", "did": "did:web:example.com" }),
        json!({ "scheme": "gs1", "ai": "416", "gln": "4012345000009" }),
        json!({ "scheme": "gs1", "ai": "414", "gln": "4012345000009", "extra": 1 }),
        json!({ "scheme": "icd", "icd": "0199", "value": " " }),
    ] {
        let (by_schema, by_type) = plant(identifier.clone());
        assert!(!by_schema, "{identifier}");
        assert!(by_type, "{identifier}");
    }
}

/// A schema cannot compute the modulo-10 check digit of a GLN. A schema-valid
/// wrong digit is retained by the stored-read type, but validation still refuses
/// it before a write.
#[test]
fn a_gln_with_a_wrong_check_digit_is_read_but_refused_by_validation() {
    let (by_schema, by_type) =
        plant(json!({ "scheme": "gs1", "ai": "414", "gln": "4012345000008" }));
    assert!(
        by_schema,
        "the schema checks the shape of a GLN and not its digit"
    );
    assert!(by_type, "the stored-read type retains a wrong check digit");
    let declaration: CarbonFootprintDeclaration = serde_json::from_value(json!({
        "manufacturingPlantIdentifier": {
            "scheme": "gs1",
            "ai": "414",
            "gln": "4012345000008"
        }
    }))
    .expect("the signed payload remains readable");
    assert!(matches!(
        declaration
            .manufacturing_plant_identifier
            .expect("plant identifier")
            .validate(),
        Err(crate::identifier::ActorIdentifierError::GlnCheckDigit {
            expected: 9,
            actual: 8,
            ..
        })
    ));
}

/// A key the declaration does not know is refused by the schema and ignored by the type.
#[test]
fn an_unknown_member_is_refused_by_the_schema_and_ignored_by_the_type() {
    for declaration in [
        json!({ "carbonFootprintKgCo2e": 1.0 }),
        json!({ "review": { "reviewer": "x" } }),
    ] {
        let (by_schema, by_type) = judged_whole(&declaration);
        assert!(!by_schema && by_type, "{declaration}");
    }
}
