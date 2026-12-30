//! The submodel template of the `steel` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node steel product data template (EU ESPR carbon intensity).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "steel",
    semantic_id: "urn:odal-node:aas:submodel-template:steel-product-data:1.0",
    version: "1.0",
};
