//! The semanticId of each Submodel. Distinct from the properties inside it: an AAS
//! Submodel and an AAS Property are different concepts, and one URI cannot honestly denote
//! both.
//!
//! A product group's own template is in that group's file, with its version.

/// Odal Node product identification template.
pub const PRODUCT_IDENTIFICATION: &str =
    "urn:odal-node:aas:submodel-template:product-identification:1.0";

/// Odal Node manufacturer information template.
pub const MANUFACTURER_INFORMATION: &str =
    "urn:odal-node:aas:submodel-template:manufacturer-information:1.0";

/// Odal Node environmental impact template.
/// Will be replaced by IDTA's Carbon Footprint template once its semanticId is
/// read from the specification (IDTA 02023, v1.0.1 at time of writing).
pub const CARBON_FOOTPRINT: &str = "urn:odal-node:aas:submodel-template:carbon-footprint:1.0";

/// Odal Node material composition template.
pub const MATERIAL_COMPOSITION: &str =
    "urn:odal-node:aas:submodel-template:material-composition:1.0";

/// Odal Node repairability template.
pub const REPAIRABILITY: &str = "urn:odal-node:aas:submodel-template:repairability:1.0";

/// Odal Node generic passport template, for payloads mapped without a typed
/// product group builder.
pub const DIGITAL_PRODUCT_PASSPORT: &str =
    "urn:odal-node:aas:submodel-template:digital-product-passport:1.0";

/// Odal Node unsold goods report template (EU ESPR Arts. 24–25). Used by the
/// disclosure export, not by a product group.
pub const UNSOLD_GOODS_REPORT: &str = "urn:odal-node:aas:submodel-template:unsold-goods:1.0";
