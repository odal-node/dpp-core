//! The questions every product group answers about its own data, asked of all of them.

use serde_json::json;

use super::schema_parity::samples::fully_populated_samples;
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
