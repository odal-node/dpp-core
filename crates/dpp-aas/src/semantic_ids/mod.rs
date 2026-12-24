// Every identifier below is either in our own `urn:odal-node:` namespace or is
// a third-party identifier that was verified against its authority's own
// published source. There is deliberately no third category.
//
// This crate currently emits none. The gate and the record of what was
// evaluated and not adopted both live in `dpp-vocab` now — see
// `dpp_vocab::is_own` for the namespace test and the `idta`, `eclass` and
// `catena-x-battery-pass` vocabulary records for what was checked and why it
// was refused.
//
// Six identifiers claiming IDTA and ECLASS authority were removed on
// 2026-07-29 because they were wrong — not stale, wrong. IDTA semanticIds are
// name-based (`https://admin-shell.io/idta/nameplate/3/0/Nameplate`,
// `.../idta/CarbonFootprint/CarbonFootprint/1/0`); the removed ones used a
// `admin-shell.io/IDTA/<specification-document-number>/<v>/<v>` form that IDTA
// does not use, so no consumer would have resolved them. The ECLASS IRDI
// additionally carried Code Space Identifier `01` (Classification Class) while
// being used as a Property semanticId, where `02` is the Property space.
//
// Adopting the *correct* IDTA identifiers is a separate change and needs each
// template's field set compared against ours first. Coining an honest
// `urn:odal-node:` identifier is not a lesser option: it says "this is our
// concept" truthfully, where a wrong IRDI says "this is IDTA's concept"
// falsely, to a machine.

// ── Submodel templates ───────────────────────────────────────────────────────
// The semanticId of a Submodel. Distinct from the properties inside it: an AAS
// Submodel and an AAS Property are different concepts, and one URI cannot
// honestly denote both.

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

// A product group's own template is in that group's file, with its version.

// ── Properties ───────────────────────────────────────────────────────────────
// The semanticId of an individual SubmodelElement.

/// Product name property.
pub const PRODUCT_NAME: &str = "urn:odal-node:aas:property:product-name:1.0";

/// Manufacturer name property.
pub const MANUFACTURER_NAME: &str = "urn:odal-node:aas:property:manufacturer-name:1.0";

/// Cradle-to-gate CO₂e per unit property, in kg CO₂e.
pub const CO2E_PER_UNIT: &str = "urn:odal-node:aas:property:co2e-per-unit:1.0";

/// Overall repairability index property (EN 45554 scale).
pub const REPAIRABILITY_SCORE: &str = "urn:odal-node:aas:property:repairability-score:1.0";

/// Odal Node unsold goods report template (EU ESPR Arts. 24–25). Used by the
/// disclosure export, not by a product group.
pub const UNSOLD_GOODS_REPORT: &str = "urn:odal-node:aas:submodel-template:unsold-goods:1.0";
