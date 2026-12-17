//! [`CarbonFootprintByStage`] — the footprint of a battery model per life cycle stage.

use serde::{Deserialize, Serialize};

/// The carbon footprint of one battery model per life cycle stage, in kilograms of carbon
/// dioxide equivalent per kilowatt-hour — **Art. 7(1)(e)**, the four stages of **Annex II
/// point 4** of Regulation (EU) 2023/1542.
///
/// One member for each stage, so a stage can be stated at most once, and a stage the
/// declaration does not cover is left out. The use phase is outside the system boundary of
/// Annex II point 4, so there is no member for it.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarbonFootprintByStage {
    /// *Raw material acquisition and pre-processing*: mining and other relevant
    /// sourcing, pre-processing and transport of active materials, up to the
    /// manufacturing of battery cells and battery components, and of electric or
    /// electronic components.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_material_acquisition_and_pre_processing: Option<f64>,
    /// *Main product production*: assembly of battery cells and of batteries with the
    /// cells and the electric or electronic components.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub main_product_production: Option<f64>,
    /// *Distribution*: transport to the point of sale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distribution: Option<f64>,
    /// *End of life and recycling*: collection, dismantling and recycling.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_of_life_and_recycling: Option<f64>,
}
