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
fn every_stated_chemical_symbol_is_emitted_once_and_the_list_wins_over_the_legacy_symbol() {
    let cadmium = format!("{BATTERY}battery-chemical-symbol#cadmiumSymbol");
    let lead = format!("{BATTERY}battery-chemical-symbol#leadSymbol");
    // A battery over both thresholds states both, whatever the legacy symbol says.
    let data = with_field("ev", "chemicalSymbols", json!(["lead", "cadmium", "lead"]));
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
/// is read from the link, and no `language` is written.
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
            "dismantlingInformationDocument": {
                "url": "https://example.com/docs/dismantling",
                "mediaType": "text/html"
            },
            "sparePartsDocument": {
                "url": "https://example.com/docs/spare-parts.xlsx",
                "mediaType": "application/vnd.ms-excel",
                "title": "Spare parts"
            },
            "safetyMeasuresDocument": {
                "url": "https://example.com/docs/safety.pdf",
                "mediaType": "application/pdf"
            },
            "testReportDocument": {
                "url": "https://example.com/docs/test-report.pdf",
                "mediaType": "application/pdf",
                "title": "Test report"
            }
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
