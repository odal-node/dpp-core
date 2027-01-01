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
//! - [`payload`] — the questions each product group answers in its own file, its rules
//!   included. Shared code asks them and never reads a group's fields.
//! - [`content_rules`] — what an act has a passport state before its first publish.
//! - `readers` — who reads what, for a group whose act has not said so.
//!
//! Adding a product group: add `data/{product group}.rs`, a variant to [`ProductGroupData`], an arm
//! to [`ProductGroup`], and (for a type that several groups share) an entry in `data/common/`.

pub mod carbon_footprint;
pub mod content_rules;
pub mod data;
pub mod group;
pub mod payload;
mod readers;
pub mod repairability_score;
#[cfg(test)]
mod tests;

pub use carbon_footprint::{
    CarbonFootprint, CarbonFootprintClass, CarbonFootprintClassError, LifecycleStage,
    SystemBoundary,
};
pub use content_rules::MandatoryContent;
pub use data::{
    AluminiumData, AluminiumProductionRoute, AsWritten, BatteryChemistries,
    BatteryChemistriesError, BatteryChemistry, BatteryData, BatteryStatus, BatteryType,
    CarbonFootprintByStage, CarbonFootprintDeclaration, CarbonFootprintReview,
    CarbonFootprintReviewType, ChemicalSymbols, ChemicalSymbolsError, ConstructionData,
    CriticalRawMaterial, DetergentData, DeviceType, DueDiligenceOperatorScope, DynamicPerformance,
    EarlierWords, ElectronicsData, EnergyEfficiencyClass, EnvironmentalReading, ExpectedLifetime,
    FibreEntry, FurnitureData, HarmfulEvents, HazardSymbol, HazardousSubstance, Histogram,
    HistogramBin, HistogramError, HistogramRangeUnit, HistogramValueUnit, MaterialComposition,
    MattressData, ProductGroupData, SelfDischargeRate, SelfDischargeReading, SelfDischargeUnit,
    StateOfChargeHistogram, StateOfChargeReading, StateOfHealth, SteelData, SteelProductionRoute,
    SurfactantEntry, SvhcSubstance, TemperatureHistogram, TemperatureRange, TextileData, ToyData,
    TyreData, UnmodelledPayload, UsageHistory, WasteBatteryManagement,
    battery_recycled_chemistry_conflicts, validate_battery_operating_temp,
    validate_fibre_composition, validate_surfactants, validate_svhc_substances,
};
pub use group::ProductGroup;
pub use payload::ProductGroupPayload;
pub use repairability_score::{RepairCriterion, RepairabilityScore};
