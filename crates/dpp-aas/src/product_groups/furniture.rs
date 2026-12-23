//! The submodel template of the `furniture` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node furniture product data template (EU ESPR Working Plan 2025-2030).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "furniture",
    semantic_id: "urn:odal-node:aas:submodel-template:furniture-product-data:1.0",
    version: "1.0",
};
