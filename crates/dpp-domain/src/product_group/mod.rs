//! Typed, product group-specific DPP data for the EU ESPR framework.
//!
//! Each EU product group delegated act (Battery Regulation 2023/1542, upcoming Textile DPP, etc.)
//! defines its own mandatory fields. This module contains typed Rust structs for each
//! supported product group and a discriminated union [`ProductGroupData`] that replaces the old opaque
//! `compliance_data: serde_json::Value` field on `Passport`.
//!
//! ## Module layout
//!
//! - [`group`] — the [`ProductGroup`] discriminant.
//! - [`carbon_footprint`] — the CO₂e declaration and the vocabulary it is stated in.
//! - [`repairability_score`] — the non-regulatory repairability heuristic.
//! - [`data`]    — one file per product group + the [`ProductGroupData`] union.
//!
//! The thin adapters onto `dpp-rules` cross-field validators moved to
//! [`crate::validation::rules`] — there is one validation module now, not two.
//!
//! Adding a product group: add `data/{product group}.rs`, a variant to [`ProductGroupData`], an arm
//! to [`ProductGroup`], and (for shared payloads) an entry in `data/shared.rs`.

pub mod carbon_footprint;
pub mod data;

pub mod group;
pub mod payload;
pub mod repairability_score;
#[cfg(test)]
mod tests;

pub use carbon_footprint::{
    CarbonFootprint, CarbonFootprintClass, CarbonFootprintClassError, LifecycleStage,
    SystemBoundary,
};
pub use data::{
    AluminiumData, BatteryChemistry, BatteryData, BatteryStatus, BatteryType,
    CarbonFootprintByStage, CarbonFootprintDeclaration, CarbonFootprintReview,
    CarbonFootprintReviewType, ChemicalSymbols, ChemicalSymbolsError, ConstructionData,
    CriticalRawMaterial, DetergentData, DeviceType, DueDiligenceAssurances,
    DueDiligenceAssurancesError, DueDiligenceOperatorScope, DynamicPerformance, ElectronicsData,
    EnergyEfficiencyClass, EnvironmentalReading, ExpectedLifetime, FibreEntry, FurnitureData,
    HarmfulEvents, HazardSymbol, HazardousSubstance, Histogram, HistogramBin, HistogramError,
    HistogramRangeUnit, HistogramValueUnit, MaterialComposition, MattressData, ProductGroupData,
    ProductionRoute, SelfDischargeRate, SelfDischargeReading, SelfDischargeUnit,
    StateOfChargeHistogram, StateOfChargeReading, StateOfHealth, SteelData, SurfactantEntry,
    SvhcSubstance, TemperatureHistogram, TemperatureRange, TextileData, ToyData, TyreData,
    UnmodelledPayload, UsageHistory, WasteBatteryManagement,
};
pub use group::ProductGroup;
pub use payload::ProductGroupPayload;
pub use repairability_score::{RepairCriterion, RepairabilityScore};
