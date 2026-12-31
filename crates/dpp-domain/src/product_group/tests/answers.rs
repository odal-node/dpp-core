//! The questions every product group answers about its own data, asked of all of them.

use serde_json::json;

use super::schema_parity::samples::{battery_of_v2_12, fully_populated_samples};
use crate::product_group::{ProductGroup, ProductGroupData};

/// `ZZ` is two capital letters, which is all a schema can ask for, and it is no country.
#[test]
fn every_group_that_states_a_country_of_origin_refuses_one_that_does_not_exist() {
    let mut asked = Vec::new();
    for sample in fully_populated_samples() {
        let group = sample.product_group();
        assert!(sample.cross_field_errors().is_empty(), "{group:?}");

        let mut wire = serde_json::to_value(&sample).expect("a sample serialises");
        if wire.get("countryOfOrigin").is_none() {
            continue;
        }
        wire["countryOfOrigin"] = json!("ZZ");
        let data: ProductGroupData = serde_json::from_value(wire).expect("still the shape");
        let fields: Vec<String> = data
            .cross_field_errors()
            .into_iter()
            .map(|e| e.field)
            .collect();
        assert_eq!(fields, ["/countryOfOrigin"], "{group:?}");
        asked.push(group);
    }
    assert_eq!(asked.len(), 8, "{asked:?}");
}

/// The two link fields whose schema says "URL or" something else.
const LINK_OR_TEXT: [&str; 2] = [
    "battery.disassemblyInstructionsUrl",
    "textile.repairHistoryUrl",
];

/// Every field that is called a link holds one, or nothing, or a text where its schema says so.
/// The schemas take any text in all of them.
#[test]
fn every_link_a_group_states_is_a_web_address() {
    let mut asked = Vec::new();
    for sample in fully_populated_samples() {
        // v2.12.0 is the last version with both of a battery's link fields.
        let sample = match sample {
            ProductGroupData::Battery(_) => ProductGroupData::Battery(Box::new(battery_of_v2_12())),
            other => other,
        };
        let group = sample.product_group();
        let wire = serde_json::to_value(&sample).expect("a sample serialises");
        let members = wire.as_object().expect("an object");
        for link in members.keys().filter(|name| name.ends_with("Url")) {
            let name = format!("{}.{link}", group.catalog_key());
            let refused = |text: &str| {
                let mut wire = wire.clone();
                wire[link] = json!(text);
                let data: ProductGroupData = serde_json::from_value(wire).expect("still the shape");
                let errors = data.cross_field_errors().into_iter();
                let fields: Vec<_> = errors.map(|e| e.field).collect();
                assert!(
                    fields.is_empty() || fields == [format!("/{link}")],
                    "{fields:?}"
                );
                !fields.is_empty()
            };
            for address in [
                "javascript:alert(1)",
                "javascript: alert(1)",
                " JavaScript:alert(1)",
                "\u{1}java\nscript\t:alert(1)",
                "data:text/html,a b",
                "ms-msdt:/id",
                "https://",
                "https://example.com/a b",
                "https:example.com",
            ] {
                assert!(refused(address), "{name} {address:?}");
            }
            for text in [
                "/repairs",
                "example.com/repairs",
                "Step 1: remove the lid",
                "Lid: four screws",
                "Repairs:\n2026-01-02 zip",
                "Repairs:",
                r#"[{"on": "2026-01-02", "part": "zip"}]"#,
                "2026-01-02T10:00 zip",
            ] {
                let is_text = LINK_OR_TEXT.contains(&name.as_str());
                assert_eq!(refused(text), !is_text, "{name} {text:?}");
            }
            for fine in ["HTTPS://example.com/a", "http://example.com", "", " "] {
                assert!(!refused(fine), "{name} {fine:?}");
            }
            asked.push(name);
        }
    }
    asked.sort_unstable();
    assert_eq!(
        asked,
        [
            "battery.disassemblyInstructionsUrl",
            "battery.dueDiligenceUrl",
            "construction.epdUrl",
            "electronics.disassemblyInstructionsUrl",
            "electronics.repairManualUrl",
            "furniture.disassemblyInstructionsUrl",
            "mattress.disassemblyInstructionsUrl",
            "textile.repairHistoryUrl",
        ]
    );
}

#[test]
fn a_textile_refuses_raw_material_from_a_country_that_does_not_exist() {
    let mut data = super::common::test_textile_data();
    data.country_of_raw_material_origin = Some("ZZ".to_owned());
    let errors = ProductGroupData::Textile(Box::new(data)).cross_field_errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].field, "/countryOfRawMaterialOrigin");
}

/// A passport without data has nobody to ask, so the group itself says whether its act
/// lists mandatory content. The two answers have to be the same.
#[test]
fn the_group_and_its_data_agree_on_whether_content_is_mandatory() {
    let mut with_content = Vec::new();
    for sample in fully_populated_samples() {
        let group = sample.product_group();
        let of_the_data = sample.mandatory_content().is_some();
        assert_eq!(group.has_mandatory_content(), of_the_data, "{group:?}");
        if of_the_data {
            with_content.push(group);
        }
    }
    assert_eq!(with_content, [ProductGroup::Battery]);
}

/// A route of the one metal is not a route of the other.
#[test]
fn a_production_route_is_read_by_the_metal_that_has_it() {
    use crate::product_group::{AluminiumProductionRoute, SteelProductionRoute};

    for (wire, steel, aluminium) in [
        (
            "electric-arc",
            SteelProductionRoute::ElectricArc,
            AluminiumProductionRoute::Other,
        ),
        (
            "secondary-recycled",
            SteelProductionRoute::Other,
            AluminiumProductionRoute::SecondaryRecycled,
        ),
    ] {
        assert_eq!(
            serde_json::from_value::<SteelProductionRoute>(json!(wire)).expect("read"),
            steel
        );
        assert_eq!(
            serde_json::from_value::<AluminiumProductionRoute>(json!(wire)).expect("read"),
            aluminium
        );
    }
}

/// What a group answers about itself is what its data states, and a question its act does
/// not ask is answered with nothing, never with an empty value.
#[test]
fn every_group_answers_with_what_its_data_states() {
    let mut with_substances = Vec::new();
    for sample in fully_populated_samples() {
        let group = sample.product_group();
        let wire = serde_json::to_value(&sample).expect("a sample serialises");

        let identifier = sample.product_identifier().map(|id| json!(id));
        assert_eq!(
            identifier.as_ref(),
            wire.get("productIdentifier"),
            "{group:?}"
        );

        let model = sample.model_identifier().map(|id| json!(id));
        assert_eq!(model.as_ref(), wire.get("batteryModelId"), "{group:?}");

        let substances = sample.svhc_substances().map(|list| json!(list));
        assert_eq!(substances.as_ref(), wire.get("svhcSubstances"), "{group:?}");
        if substances.is_some() {
            with_substances.push(group);
        }
    }
    assert!(!with_substances.is_empty());
}

/// The rule between the fields of one substance is run by each group that declares any.
#[test]
fn every_group_that_declares_substances_refuses_one_that_cannot_be_right() {
    let mut asked = 0;
    for sample in fully_populated_samples() {
        let group = sample.product_group();
        let mut wire = serde_json::to_value(&sample).expect("a sample serialises");
        if wire.get("svhcSubstances").is_none() {
            continue;
        }
        // A check digit that belongs to another number.
        wire["svhcSubstances"][0]["casNumber"] = json!("117-81-8");
        let data: ProductGroupData = serde_json::from_value(wire).expect("still the shape");
        let fields: Vec<String> = data
            .cross_field_errors()
            .into_iter()
            .map(|e| e.field)
            .collect();
        assert_eq!(fields, ["/svhcSubstances"], "{group:?}");
        asked += 1;
    }
    assert!(asked > 0);
}
