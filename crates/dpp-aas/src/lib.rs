//! `dpp-aas` — Asset Administration Shell (IDTA) projection of a passport.
//!
//! The IDTA AAS metamodel (IDTA-01001-3-0) is the interoperability standard
//! used by EU Industry 4.0 and Catena-X data spaces. Passports published
//! through Odal Node must be expressible as AAS shells + submodels for
//! ecosystem registry interoperability.
//!
//! Pure, stateless crate with no I/O or network dependencies. Compiles to both
//! `std` and `wasm32`.
//!
//! ## Key types
//!
//! - [`AasShell`] — top-level container; holds [`AssetInformation`] (linking the
//!   shell to the physical product via GS1 GTIN) and references to its submodels.
//! - [`AasSubmodel`] — one logical grouping of product data, e.g.
//!   `ProductIdentification`, `EnvironmentalImpact`, `BatteryTechnicalData`.
//! - [`AasSubmodelElement`] — leaf value ([`AasProperty`]), group
//!   ([`AasCollection`]), or external link ([`AasReference`]).
//!
//! ## Primary entry point
//!
//! [`build_aas_from_passport`] maps a typed [`Passport`](dpp_domain::Passport)
//! plus an [`AssetIdentity`] into a complete `(AasShell, Vec<AasSubmodel>)` holding what
//! the given audience may see. The shell references its submodels
//! by ID following the IDTA AAS Part 2 API pattern — shell and submodels are
//! served from separate endpoints.
//!
//! Always produces five core submodels: `ProductIdentification`,
//! `ManufacturerInformation`, `EnvironmentalImpact`, `MaterialComposition`,
//! `Repairability`. If `passport.product_group_data` is `Some`, a sixth
//! product group-specific submodel is appended (`BatteryTechnicalData`,
//! `TextileMaterialDeclaration`, `ElectronicsProductData`, or a generic
//! `ProductGroupData` fallback for product groups without a dedicated template yet).
//!
//! The lower-level [`map_dpp_to_aas_submodel`] remains available as a generic
//! JSON-to-submodel escape hatch.
//!
//! # This crate emits identifiers, not conformance to a template
//!
//! The output has the shape of the metamodel. It follows no published IDTA submodel
//! template, and nothing here should be described as an IDTA-conformant submodel.
//!
//! Every `semanticId` emitted is either in the `urn:odal-node:` namespace — our
//! own concept, honestly named — or is a term the
//! [`dpp-vocab`](../dpp_vocab/index.html) crate records as read, in a vocabulary
//! it records as verified. That rule is enforced by a test, not by a comment,
//! because six identifiers claiming IDTA and ECLASS authority once sat here
//! behind comments asking someone to check them.
//!
//! Split out of [`dpp-digital-link`], which retains the GS1 parser this used to
//! ship alongside.
//!
//! [`dpp-digital-link`]: https://docs.rs/dpp-digital-link

pub mod semantic_ids;

mod builder;
mod identity;
mod mapper;
mod model;
mod product_groups;
mod property;
mod templates;
#[cfg(test)]
mod tests;
mod unsold_goods;

pub use builder::{AasError, build_aas_environment, build_aas_from_passport};
pub use identity::{AssetIdentity, RESERVED_ASSET_ID_NAMES};
pub use mapper::map_dpp_to_aas_submodel;
pub use model::{
    AasCollection, AasDataType, AasEnvironment, AasLangString, AasMultiLanguageProperty,
    AasProperty, AasReference, AasSemId, AasSemIdKey, AasShell, AasSubmodel, AasSubmodelElement,
    AssetInformation, SpecificAssetId,
};
pub use property::{
    MAX_LANG_STRING_TEXT_CHARS, boolean_property, double_property, integer_property,
    multi_language_property, string_property,
};
pub use templates::{SubmodelTemplate, placeholder_templates, product_group_submodel_template};
pub use unsold_goods::build_unsold_goods_environment;

/// Compile-checks this crate's README examples.
///
/// A README example is a public claim about the API, and nothing else in the
/// build compiles one. Without this, a README can advertise a function that
/// does not exist — which is exactly what happened before this harness landed.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
