//! The submodel template of the `tyre` product group. Its data has no typed mapper, so it
//! projects as a generic submodel.

use crate::templates::SubmodelTemplate;

/// Odal Node tyre product data template (EU Regulation 2020/740).
pub(super) const TEMPLATE: SubmodelTemplate = SubmodelTemplate {
    product_group_key: "tyre",
    semantic_id: "urn:odal-node:aas:submodel-template:tyre-product-data:1.0",
    version: "1.0",
};
