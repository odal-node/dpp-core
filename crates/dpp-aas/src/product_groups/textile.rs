use dpp_domain::TextileData;

use crate::mapper::members_not_in;
use crate::model::{AasCollection, AasReference, AasSemId, AasSubmodel, AasSubmodelElement};
use crate::property::{double_property, string_property, svhc_substance_element};
use crate::templates::SubmodelTemplate;

/// Odal Node textile material declaration template.
/// Will be replaced when IDTA publishes an official textile submodel template.
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "textile",
    semantic_id: "urn:odal-node:aas:submodel-template:textile-material:1.0",
    version: "1.0",
};

pub(super) fn build_textile_submodel(t: &TextileData, passport_id: &str) -> AasSubmodel {
    let mut elements = vec![
        string_property("countryOfOrigin", &t.country_of_origin, None),
        string_property("careInstructions", &t.care_instructions, None),
        string_property(
            "chemicalComplianceStandard",
            &t.chemical_compliance_standard,
            None,
        ),
    ];

    let fibre_items = t
        .fibre_composition
        .iter()
        .enumerate()
        .map(|(i, fe)| {
            let mut fe_elems = vec![
                string_property("fibre", &fe.fibre, None),
                double_property("pct", fe.pct, None),
            ];
            if let Some(ref country) = fe.country_of_origin {
                fe_elems.push(string_property("countryOfOrigin", country, None));
            }
            AasSubmodelElement::SubmodelElementCollection(AasCollection {
                id_short: format!("fibre_{i}"),
                value: fe_elems,
                semantic_id: None,
            })
        })
        .collect();
    elements.push(AasSubmodelElement::SubmodelElementCollection(
        AasCollection {
            id_short: "fibreComposition".into(),
            value: fibre_items,
            semantic_id: None,
        },
    ));

    macro_rules! push_opt_double {
        ($opt:expr, $id:literal) => {
            if let Some(v) = $opt {
                elements.push(double_property($id, v, None));
            }
        };
    }

    push_opt_double!(t.recycled_content_pct, "recycledContentPct");
    push_opt_double!(t.carbon_footprint_kg_co2e, "carbonFootprintKgCo2e");
    push_opt_double!(t.water_use_litres, "waterUseLitres");
    push_opt_double!(
        t.microplastic_shedding_mg_per_wash,
        "microplasticSheddingMgPerWash"
    );
    push_opt_double!(t.repair_score, "repairScore");
    push_opt_double!(t.durability_score, "durabilityScore");
    push_opt_double!(t.pef_score, "pefScore");

    if let Some(ref url) = t.repair_history_url {
        elements.push(AasSubmodelElement::ReferenceElement(
            AasReference::external("repairHistoryUrl", url),
        ));
    }

    if let Some(ref svhcs) = t.svhc_substances {
        let items = svhcs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut collection = svhc_substance_element(
                    i,
                    &s.cas_number,
                    &s.substance_name,
                    s.concentration_pct,
                    s.location_in_product.as_deref(),
                );
                if let Some(ref scip) = s.scip_notification_id {
                    collection
                        .value
                        .push(string_property("scipNotificationId", scip, None));
                }
                AasSubmodelElement::SubmodelElementCollection(collection)
            })
            .collect();
        elements.push(AasSubmodelElement::SubmodelElementCollection(
            AasCollection {
                id_short: "svhcSubstances".into(),
                value: items,
                semantic_id: None,
            },
        ));
    }

    let rest = members_not_in(&elements, t);
    elements.extend(rest);

    AasSubmodel {
        id: format!("urn:odal-node:dpp:{passport_id}:textile-material-declaration"),
        id_short: "TextileMaterialDeclaration".into(),
        model_type: "Submodel".into(),
        kind: "Instance".into(),
        semantic_id: Some(AasSemId::external(TEMPLATE.semantic_id)),
        submodel_elements: elements,
    }
}
