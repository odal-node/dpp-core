//! The submodel template of the `aluminium` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node aluminium product data template (EU ESPR Working Plan 2025-2030, CBAM-aligned).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "aluminium",
    semantic_id: "urn:odal-node:aas:submodel-template:aluminium-product-data:1.0",
    version: "1.0",
};
