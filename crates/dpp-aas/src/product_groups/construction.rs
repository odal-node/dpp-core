//! The submodel template of the `construction` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node construction product data template (EU CPR 2024/3110).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "construction",
    semantic_id: "urn:odal-node:aas:submodel-template:construction-product-data:1.0",
    version: "1.0",
};
