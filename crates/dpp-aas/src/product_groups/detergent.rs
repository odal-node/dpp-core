//! The submodel template of the `detergent` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node detergent product data template (EU 2026/405).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "detergent",
    semantic_id: "urn:odal-node:aas:submodel-template:detergent-product-data:1.0",
    version: "1.0",
};
