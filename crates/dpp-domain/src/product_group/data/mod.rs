//! Per-product group typed payloads and the discriminated [`ProductGroupData`] union.
//!
//! One file per product group, mirroring the per-product group catalog manifests and JSON
//! schemas 1:1. [`common`] holds payload types used by more than one product group.

pub mod aluminium;
pub mod battery;
pub mod common;
pub mod construction;
pub mod detergent;
pub mod electronics;
pub mod furniture;
pub mod mattress;
pub mod product_group_data;
pub mod steel;
#[cfg(test)]
mod tests;
pub mod textile;
pub mod toy;
pub mod tyre;
pub mod unmodelled;

pub use aluminium::{AluminiumData, AluminiumProductionRoute};
pub use battery::{
    AsWritten, BatteryChemistries, BatteryChemistriesError, BatteryChemistry, BatteryData,
    BatteryStatus, BatteryType, CarbonFootprintByStage, CarbonFootprintDeclaration,
    CarbonFootprintReview, CarbonFootprintReviewType, ChemicalSymbols, ChemicalSymbolsError,
    DueDiligenceOperatorScope, DynamicPerformance, EarlierWords, EnvironmentalReading,
    ExpectedLifetime, HarmfulEvents, HazardSymbol, HazardousSubstance, Histogram, HistogramBin,
    HistogramError, HistogramRangeUnit, HistogramValueUnit, MaterialComposition, SelfDischargeRate,
    SelfDischargeReading, SelfDischargeUnit, StateOfChargeHistogram, StateOfChargeReading,
    StateOfHealth, TemperatureHistogram, TemperatureRange, UsageHistory, WasteBatteryManagement,
    battery_recycled_chemistry_conflicts, validate_battery_operating_temp,
};
pub use common::{CriticalRawMaterial, SvhcSubstance, validate_svhc_substances};
pub use construction::ConstructionData;
pub use detergent::{DetergentData, SurfactantEntry, validate_surfactants};
pub use electronics::{
    DeviceType, ElectronicsData, EnergyEfficiencyClass, IndexScopeExclusion, PriorityPartScores,
    RepairabilityIndexDeclaration,
};
pub use furniture::FurnitureData;
pub use mattress::MattressData;
pub use product_group_data::ProductGroupData;
pub use steel::{SteelData, SteelProductionRoute};
pub use textile::{FibreEntry, TextileData, validate_fibre_composition};
pub use toy::ToyData;
pub use tyre::TyreData;
pub use unmodelled::UnmodelledPayload;
