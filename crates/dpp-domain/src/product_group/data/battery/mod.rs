//! Battery (EU Battery Regulation 2023/1542).

mod bin_units;
mod category;
mod chemical_symbols;
mod chemistry;
mod data;
mod dynamic_performance;
mod environmental_reading;
mod error;
mod expected_lifetime;
mod facts;
mod harmful_events;
mod hazardous_substance;
mod histogram;
mod material_composition;
mod operator_scope;
mod self_discharge_reading;
mod state_of_charge_reading;
mod state_of_health;
mod status;
mod temperature_range;
#[cfg(test)]
mod tests;
mod usage_history;
mod waste_battery_management;

pub use bin_units::{HistogramRangeUnit, HistogramValueUnit};
pub use category::BatteryType;
pub use chemical_symbols::ChemicalSymbols;
pub use chemistry::BatteryChemistry;
pub use data::BatteryData;
pub use dynamic_performance::DynamicPerformance;
pub use environmental_reading::EnvironmentalReading;
pub use error::{ChemicalSymbolsError, HistogramError};
pub use expected_lifetime::ExpectedLifetime;
pub use harmful_events::HarmfulEvents;
pub use hazardous_substance::{HazardSymbol, HazardousSubstance};
pub use histogram::{Histogram, HistogramBin};
pub use material_composition::MaterialComposition;
pub use operator_scope::DueDiligenceOperatorScope;
pub use self_discharge_reading::{SelfDischargeReading, SelfDischargeUnit};
pub use state_of_charge_reading::StateOfChargeReading;
pub use state_of_health::StateOfHealth;
pub use status::BatteryStatus;
pub use temperature_range::TemperatureRange;
pub use usage_history::UsageHistory;
pub use waste_battery_management::WasteBatteryManagement;
