//! [`CarbonFootprintDeclaration`] — the carbon footprint declaration of Art. 7 of Regulation
//! (EU) 2023/1542, for one battery model made at one plant.

use serde::{Deserialize, Serialize};

use super::carbon_footprint_review::CarbonFootprintReview;
use super::carbon_footprint_stages::CarbonFootprintByStage;
use crate::document::DocumentReference;
use crate::identifier::ActorIdentifier;
use crate::product_group::CarbonFootprintClass;

/// The carbon footprint declaration of a battery model, as the passport states it —
/// **Annex XIII point 1(c)**.
///
/// Art. 7(1) has the declaration drawn up *"for each battery model per manufacturing
/// plant"*, so this object names the plant it is for, beside the footprint. It holds what
/// Art. 7(1) points (d) to (g) and Art. 7(2) list, as the operator states them. Every
/// member is optional, so a declaration can be written one item at a time, and none is
/// computed from another: not the per-stage figures from the total, not the class from
/// the figure.
///
/// Distinct from [`BatteryData::co2e_per_unit_kg`](super::BatteryData::co2e_per_unit_kg),
/// which is per battery unit, and from the class beside it, which stays readable as the
/// legacy form of [`performance_class`](Self::performance_class). The passport envelope's
/// `co2ePerUnit` is a third figure and is not touched.
///
/// The Commission's guidance has the declaration not filled or displayed as of February
/// 2027, until an implementing act sets its format, so the publish gate refuses a published
/// passport that states it. A draft may.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CarbonFootprintDeclaration {
    /// The carbon footprint of the battery in kilograms of carbon dioxide equivalent per
    /// kilowatt-hour of the total energy the battery provides over its expected service
    /// life — **Art. 7(1)(d)**. The unit is the key's: it is never a figure per battery.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carbon_footprint_kg_co2e_per_kwh: Option<f64>,

    /// The footprint differentiated by life cycle stage — **Art. 7(1)(e)**, stages as
    /// Annex II point 4 lists them. One member per stage, so a stage cannot be stated
    /// twice. Each figure is in kilograms of carbon dioxide equivalent per kilowatt-hour,
    /// as the key says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub life_cycle_stages_kg_co2e_per_kwh: Option<CarbonFootprintByStage>,

    /// The identification number of the EU declaration of conformity of the battery —
    /// **Art. 7(1)(f)**. A number, not the declaration, which is
    /// [`BatteryData::eu_declaration_of_conformity_document`](super::BatteryData::eu_declaration_of_conformity_document).
    /// It holds no language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eu_declaration_of_conformity_number: Option<String>,

    /// The public version of the study that supports the figures above — **Art. 7(1)(g)**,
    /// *"a web link giving access to a public version of the study"*.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_study_document: Option<DocumentReference>,

    /// The review of the study. See [`CarbonFootprintReview`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<CarbonFootprintReview>,

    /// The background database the study draws its secondary data from, named as free
    /// text. It holds no language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_database: Option<String>,

    /// The manufacturing plant the declaration is for — **Art. 7(1)(c)** and (2), which
    /// have it per battery model *per manufacturing plant*.
    ///
    /// The identifier a plant has on the passport's own `facility`, held by value: the
    /// declaration does not point into the envelope, because the plant a declaration
    /// applies to is the plant the study covers, and nothing makes it the plant that
    /// made this unit. The two are not compared. A reader that wants to know whether they
    /// are the same plant compares the identifiers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manufacturing_plant_identifier: Option<ActorIdentifier>,

    /// The carbon footprint performance class of the battery model at that plant —
    /// **Art. 7(2)**, verbatim from the delegated act that established the scale.
    /// Supersedes [`BatteryData::carbon_footprint_class`](super::BatteryData::carbon_footprint_class),
    /// which holds the class once for the model and stays readable.
    ///
    /// Meaningless without the two members below: the same label denotes different
    /// thresholds under different revisions of the scale.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub performance_class: Option<CarbonFootprintClass>,

    /// The identifier of the ruleset whose class boundaries produced
    /// [`performance_class`](Self::performance_class).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub performance_class_ruleset_id: Option<String>,

    /// The version of the ruleset identified by
    /// [`performance_class_ruleset_id`](Self::performance_class_ruleset_id).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub performance_class_ruleset_version: Option<String>,
}
