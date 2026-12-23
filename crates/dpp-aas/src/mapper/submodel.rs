//! Maps passport data onto an AAS submodel.

use crate::model::{AasCollection, AasSemId, AasSubmodel, AasSubmodelElement};
use crate::property::{boolean_property, double_property, integer_property, string_property};

/// Map a raw JSON payload to a single AAS Submodel.
///
/// This is a generic escape hatch. For typed passports use
/// [`build_aas_from_passport`](crate::build_aas_from_passport), which produces
/// multiple named submodels with
/// semantic IDs and physical units.
///
/// `submodel_id` should be a unique URI for this DPP instance.
pub fn map_dpp_to_aas_submodel(submodel_id: &str, dpp_data: &serde_json::Value) -> AasSubmodel {
    let elements = match dpp_data {
        serde_json::Value::Object(map) => map
            .iter()
            .map(|(key, val)| json_value_to_element(key, val))
            .collect(),
        _ => vec![],
    };
    AasSubmodel {
        id: submodel_id.into(),
        id_short: "DigitalProductPassport".into(),
        model_type: "Submodel".into(),
        kind: "Instance".into(),
        semantic_id: Some(AasSemId::external(
            crate::semantic_ids::DIGITAL_PRODUCT_PASSPORT,
        )),
        submodel_elements: elements,
    }
}

/// The members of `data` that `wanted` names and that have a value, as the generic mapper
/// writes them.
///
/// A typed mapper calls this for what it does not write by hand, so that a member added to
/// the type later is projected and not lost.
pub(crate) fn members<T: serde::Serialize>(
    data: &T,
    wanted: impl Fn(&str) -> bool,
) -> Vec<AasSubmodelElement> {
    match serde_json::to_value(data) {
        Ok(serde_json::Value::Object(map)) => map
            .iter()
            .filter(|(key, value)| !value.is_null() && wanted(key))
            .map(|(key, value)| json_value_to_element(key, value))
            .collect(),
        _ => Vec::new(),
    }
}

/// [`members`] for every member of a product group's data that `elements` has no element
/// for yet. The product identifier is not one of them: every passport states it in its
/// `ProductIdentification` submodel.
pub(crate) fn members_not_in<T: serde::Serialize>(
    elements: &[AasSubmodelElement],
    data: &T,
) -> Vec<AasSubmodelElement> {
    members(data, |key| {
        key != "productIdentifier" && elements.iter().all(|element| element.id_short() != key)
    })
}

pub(crate) fn json_value_to_element(key: &str, value: &serde_json::Value) -> AasSubmodelElement {
    match value {
        serde_json::Value::String(s) => string_property(key, s, None),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                integer_property(key, i, None)
            } else if let Some(f) = n.as_f64() {
                double_property(key, f, None)
            } else {
                string_property(key, &n.to_string(), None)
            }
        }
        serde_json::Value::Bool(b) => boolean_property(key, *b, None),
        serde_json::Value::Object(map) => {
            // A member that is `null` states nothing, which an empty text does not say.
            let children: Vec<AasSubmodelElement> = map
                .iter()
                .filter(|(_, v)| !v.is_null())
                .map(|(k, v)| json_value_to_element(k, v))
                .collect();
            AasSubmodelElement::SubmodelElementCollection(AasCollection {
                id_short: key.into(),
                value: children,
                semantic_id: None,
            })
        }
        serde_json::Value::Array(arr) => {
            let children: Vec<AasSubmodelElement> = arr
                .iter()
                .enumerate()
                .map(|(i, v)| json_value_to_element(&format!("item_{i}"), v))
                .collect();
            AasSubmodelElement::SubmodelElementCollection(AasCollection {
                id_short: key.into(),
                value: children,
                semantic_id: None,
            })
        }
        serde_json::Value::Null => string_property(key, "", None),
    }
}
