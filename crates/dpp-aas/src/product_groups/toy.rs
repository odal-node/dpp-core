//! The submodel template of the `toy` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node toy product data template (EU 2025/2509).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "toy",
    semantic_id: "urn:odal-node:aas:submodel-template:toy-product-data:1.0",
    version: "1.0",
};
