//! The typed document references and the chemical symbols, as the model takes them.

use serde_json::{Value, json};

use super::common::{passport_with, with_field, with_fields};
use super::omission::project;
use crate::semantic::{AccessLevel, BatteryProjection};

const BATTERY: &str = "https://repository.product-passport.ec.europa.eu/product/batteries/vocabs/";

fn element<'a>(projection: &'a BatteryProjection, level: AccessLevel, key: &str) -> &'a Value {
    projection.documents[&level]
        .get(key)
        .unwrap_or_else(|| panic!("`{key}` is missing from the {} document", level.key()))
}

#[test]
fn every_stated_chemical_symbol_is_emitted_and_the_list_wins_over_the_legacy_symbol() {
    let cadmium = format!("{BATTERY}battery-chemical-symbol#cadmiumSymbol");
    let lead = format!("{BATTERY}battery-chemical-symbol#leadSymbol");
    // A battery over both thresholds states both, whatever the legacy symbol says.
    let data = with_field("ev", "chemicalSymbols", json!(["lead", "cadmium"]));
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "chemicalSymbol"),
        &json!([lead, cadmium])
    );
    // An empty list states nothing, so the legacy symbol still answers.
    let data = with_field("ev", "chemicalSymbols", json!([]));
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "chemicalSymbol"),
        &json!([cadmium])
    );
    // Neither stated: left out, with its reason.
    let data = with_fields(
        "ev",
        json!({ "chemicalSymbols": Value::Null, "hazardSymbol": Value::Null }),
    );
    let projection = project(&passport_with(data));
    assert!(
        projection.documents[&AccessLevel::Pub]
            .get("chemicalSymbol")
            .is_none()
    );
}

/// A typed document reference reaches the model as its `relatedResource`: the media type the
/// passport stores as `contentType`, the link as `url`, the title as `resourceTitle`. Nothing
/// is read from the link, and the `language` is written only where the passport declares one.
#[test]
fn a_typed_document_reference_is_the_models_related_resource() {
    let data = with_fields(
        "industrial",
        json!({
            "euDeclarationOfConformityDocument": {
                "url": "https://example.com/docs/declaration.pdf",
                "mediaType": "application/pdf",
                "title": "Declaration of conformity"
            },
            "dismantlingInformationDocument": [{
                "url": "https://example.com/docs/dismantling",
                "mediaType": "text/html"
            }],
            "sparePartsDocument": [{
                "url": "https://example.com/docs/spare-parts.xlsx",
                "mediaType": "application/vnd.ms-excel",
                "title": "Spare parts"
            }],
            "safetyMeasuresDocument": [{
                "url": "https://example.com/docs/safety.pdf",
                "mediaType": "application/pdf"
            }],
            "testReportDocument": [{
                "url": "https://example.com/docs/test-report.pdf",
                "mediaType": "application/pdf",
                "title": "Test report"
            }]
        }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "euDeclarationOfConformity"),
        &json!({
            "contentType": "application/pdf",
            "url": "https://example.com/docs/declaration.pdf",
            "resourceTitle": "Declaration of conformity"
        })
    );
    // The link ends in nothing the media type could be read from, and the stored one is used.
    assert_eq!(
        element(&projection, AccessLevel::Res1, "dismantlingInformation"),
        &json!({ "contentType": "text/html", "url": "https://example.com/docs/dismantling" })
    );
    assert_eq!(
        element(
            &projection,
            AccessLevel::Res1,
            "sparePartReplacementDetails"
        ),
        &json!({
            "contentType": "application/vnd.ms-excel",
            "url": "https://example.com/docs/spare-parts.xlsx",
            "resourceTitle": "Spare parts"
        })
    );
    assert_eq!(
        element(&projection, AccessLevel::Res1, "safetyMeasures"),
        &json!({ "contentType": "application/pdf", "url": "https://example.com/docs/safety.pdf" })
    );
    assert_eq!(
        element(
            &projection,
            AccessLevel::Res2,
            "complianceTestReportResults"
        ),
        &json!({
            "contentType": "application/pdf",
            "url": "https://example.com/docs/test-report.pdf",
            "resourceTitle": "Test report"
        })
    );
    for (level, name) in [
        (AccessLevel::Pub, "euDeclarationOfConformity"),
        (AccessLevel::Res1, "dismantlingInformation"),
        (AccessLevel::Res1, "sparePartReplacementDetails"),
        (AccessLevel::Res1, "safetyMeasures"),
        (AccessLevel::Res2, "complianceTestReportResults"),
    ] {
        assert!(element(&projection, level, name).get("language").is_none());
        assert!(
            !projection
                .omitted
                .iter()
                .any(|o| o.level == level && o.element == name),
            "{name}"
        );
    }
}

/// The model's `relatedResource` has a content type, a link, a title and a language, and
/// takes nothing else, and it has no element for an integrity value. A reference's integrity
/// therefore gives the projected documents no member and the omitted list no entry: the
/// documents are the ones the same references without it project.
#[test]
fn the_integrity_of_a_document_has_no_element_in_any_document() {
    let digest = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
    let reference = |name: &str, integrity: bool| {
        let mut reference = json!({
            "url": format!("https://example.com/docs/{name}.pdf"),
            "mediaType": "application/pdf",
            "title": name
        });
        if integrity {
            reference["integrity"] = json!(digest);
        }
        reference
    };
    let passport_of = |integrity: bool| {
        let data = with_fields(
            "industrial",
            json!({
                "euDeclarationOfConformityDocument": reference("declaration", integrity),
                "dismantlingInformationDocument": [reference("dismantling", integrity)],
                "sparePartsDocument": [reference("spare-parts", integrity)],
                "safetyMeasuresDocument": [reference("safety", integrity)],
                "testReportDocument": [reference("test-report", integrity)]
            }),
        );
        passport_with(data)
    };
    let (with, mut without) = (passport_of(true), passport_of(false));
    without.id = with.id;
    let (with, without) = (project(&with), project(&without));
    assert_eq!(with.documents, without.documents);
    assert_eq!(with.omitted, without.omitted);
    for document in with.documents.values() {
        let text = document.to_string().to_lowercase();
        assert!(!text.contains("integrity"), "{text}");
        assert!(!text.contains("sha256"), "{text}");
    }
}

/// The model's element holds one resource, so a list of one is that resource, and a list of
/// several is left out whole: none is chosen, none is dropped silently, and the omission says
/// why. The passport itself still holds every reference.
#[test]
fn a_list_of_several_references_is_left_out_where_the_model_takes_one() {
    let reference = |name: &str| {
        json!({
            "url": format!("https://example.com/docs/{name}.pdf"),
            "mediaType": "application/pdf"
        })
    };
    let elements = [
        (
            "sparePartsDocument",
            AccessLevel::Res1,
            "sparePartReplacementDetails",
        ),
        (
            "dismantlingInformationDocument",
            AccessLevel::Res1,
            "dismantlingInformation",
        ),
        (
            "safetyMeasuresDocument",
            AccessLevel::Res1,
            "safetyMeasures",
        ),
        (
            "testReportDocument",
            AccessLevel::Res2,
            "complianceTestReportResults",
        ),
    ];
    for (key, level, element_name) in elements {
        let one = with_field("industrial", key, json!([reference("a")]));
        let projection = project(&passport_with(one));
        assert_eq!(
            element(&projection, level, element_name),
            &json!({ "contentType": "application/pdf", "url": "https://example.com/docs/a.pdf" }),
            "{key}"
        );

        let several = with_field("industrial", key, json!([reference("a"), reference("b")]));
        let projection = project(&passport_with(several));
        assert!(
            projection.documents[&level].get(element_name).is_none(),
            "{key}"
        );
        let omitted = projection
            .omitted
            .iter()
            .find(|o| o.level == level && o.element == element_name)
            .unwrap_or_else(|| panic!("`{element_name}` is listed as omitted"));
        assert!(omitted.reason.contains("several"), "{}", omitted.reason);
    }
}

/// A document reference that declares the language it is written in reaches the model as the
/// resource's `language`, in canonical case, whichever element carries it.
#[test]
fn a_declared_document_language_is_the_resources_language() {
    let data = with_fields(
        "industrial",
        json!({
            "euDeclarationOfConformityDocument": {
                "url": "https://example.com/docs/declaration.pdf",
                "mediaType": "application/pdf",
                "language": "EN-ie"
            },
            "dismantlingInformationDocument": [{
                "url": "https://example.com/docs/dismantling",
                "mediaType": "text/html",
                "title": "Dismantling",
                "language": "ga-IE"
            }],
            "testReportDocument": [{
                "url": "https://example.com/docs/test-report.pdf",
                "mediaType": "application/pdf"
            }]
        }),
    );
    let projection = project(&passport_with(data));
    assert_eq!(
        element(&projection, AccessLevel::Pub, "euDeclarationOfConformity"),
        &json!({
            "contentType": "application/pdf",
            "url": "https://example.com/docs/declaration.pdf",
            "language": "en-IE"
        })
    );
    assert_eq!(
        element(&projection, AccessLevel::Res1, "dismantlingInformation"),
        &json!({
            "contentType": "text/html",
            "url": "https://example.com/docs/dismantling",
            "resourceTitle": "Dismantling",
            "language": "ga-IE"
        })
    );
    // One that declares none writes none.
    assert!(
        element(
            &projection,
            AccessLevel::Res2,
            "complianceTestReportResults"
        )
        .get("language")
        .is_none()
    );
}
