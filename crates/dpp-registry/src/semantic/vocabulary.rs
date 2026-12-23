//! The Commission model's code lists, and the core values each one is read from.

use dpp_domain::{
    BatteryChemistry, BatteryStatus, BatteryType, Granularity, HazardSymbol, HistogramRangeUnit,
    HistogramValueUnit, PassportStatus,
};

use super::ProjectionError;

const CORE_VOCABS: &str = "https://repository.product-passport.ec.europa.eu/core/vocabs/";
const BATTERY_VOCABS: &str =
    "https://repository.product-passport.ec.europa.eu/product/batteries/vocabs/";

/// Notations of the measurement-unit concepts the model uses.
pub(super) const KILOGRAM: &str = "kilogram";
pub(super) const AMPERE_HOUR: &str = "ampereHour";
pub(super) const VOLT: &str = "volt";
pub(super) const WATT: &str = "watt";
pub(super) const OHM: &str = "ohm";
pub(super) const PERCENT: &str = "percent";
pub(super) const DEGREE_CELSIUS: &str = "degreeCelsius";
pub(super) const RECIPROCAL_HOUR: &str = "reciprocalHour";
pub(super) const HOUR: &str = "hour";

/// The IRI of a measurement-unit concept, such as the one for `ohm`.
pub(super) fn unit(notation: &str) -> String {
    format!("{CORE_VOCABS}measurement-unit#{notation}")
}

/// The IRI of the temperature the model's value ranges are stated against.
pub(super) fn temperature() -> String {
    format!("{CORE_VOCABS}observed-characteristic#temperature")
}

/// The measurement-unit notation for the unit a histogram's bounds are stated in.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a unit this build has no notation for.
pub(super) fn histogram_range_unit(
    unit: HistogramRangeUnit,
) -> Result<&'static str, ProjectionError> {
    match unit {
        HistogramRangeUnit::Celsius => Ok(DEGREE_CELSIUS),
        HistogramRangeUnit::Percent => Ok(PERCENT),
        _ => Err(ProjectionError::UnmappedValue {
            element: "histogram.rangeUnit",
        }),
    }
}

/// The measurement-unit notation for the unit a histogram's bin values are stated in.
///
/// # Errors
///
/// [`ProjectionError::UnmappedValue`] for a unit this build has no notation for.
pub(super) fn histogram_value_unit(
    unit: HistogramValueUnit,
) -> Result<&'static str, ProjectionError> {
    match unit {
        HistogramValueUnit::Hours => Ok(HOUR),
        HistogramValueUnit::Percent => Ok(PERCENT),
        _ => Err(ProjectionError::UnmappedValue {
            element: "histogram.valueUnit",
        }),
    }
}

/// The battery category's concept, which the model's subgroup follows from.
///
/// # Errors
///
/// [`ProjectionError::NoSubgroup`] for a category the model has no subgroup for.
pub(super) fn category(category: &BatteryType) -> Result<String, ProjectionError> {
    let notation = match category {
        BatteryType::Ev => "electricVehicleBattery",
        BatteryType::Lmt => "lightMeansOfTransportBattery",
        BatteryType::Industrial => "industrialBattery",
        other => {
            return Err(ProjectionError::NoSubgroup {
                category: other.wire_str(),
            });
        }
    };
    Ok(format!("{BATTERY_VOCABS}battery-category#{notation}"))
}

/// The chemistry's concept in the battery-chemistry code list.
///
/// Solid-state and unrecognised chemistries have no concept there, so they are
/// refused rather than matched to the nearest one.
///
/// # Errors
///
/// [`ProjectionError::UnmappedChemistry`] for a chemistry with no concept.
pub(super) fn chemistry(chemistry: &BatteryChemistry) -> Result<String, ProjectionError> {
    let notation = match chemistry {
        BatteryChemistry::Lfp => "lithiumIonLFP",
        BatteryChemistry::Nmc => "lithiumIonNMC",
        BatteryChemistry::Nca => "lithiumIonNCA",
        BatteryChemistry::Lco => "lithiumIonLCO",
        BatteryChemistry::NiMh => "nickelMetalHydride",
        BatteryChemistry::NiCd => "nickelCadmium",
        BatteryChemistry::LeadAcid => "leadAcid",
        other => {
            return Err(ProjectionError::UnmappedChemistry {
                code: other.wire_str().to_owned(),
            });
        }
    };
    Ok(format!("{BATTERY_VOCABS}battery-chemistry#{notation}"))
}

/// The chemical symbol concept for a hazard symbol the passport declares.
pub(super) fn chemical_symbol(symbol: HazardSymbol) -> Result<String, ProjectionError> {
    let notation = match symbol {
        HazardSymbol::Cadmium => "cadmiumSymbol",
        HazardSymbol::Lead => "leadSymbol",
        _ => {
            return Err(ProjectionError::UnmappedValue {
                element: "hazardSymbol",
            });
        }
    };
    Ok(format!(
        "{BATTERY_VOCABS}battery-chemical-symbol#{notation}"
    ))
}

/// The battery-status concept. Core's `re-used` is the model's `reused`.
pub(super) fn battery_status(status: &BatteryStatus) -> Result<String, ProjectionError> {
    let notation = match status {
        BatteryStatus::Original => "original",
        BatteryStatus::ReUsed => "reused",
        BatteryStatus::Repurposed => "repurposed",
        BatteryStatus::Remanufactured => "remanufactured",
        BatteryStatus::Waste => "waste",
        _ => {
            return Err(ProjectionError::UnmappedValue {
                element: "batteryStatus",
            });
        }
    };
    Ok(format!("{BATTERY_VOCABS}battery-status#{notation}"))
}

/// The critical raw material concept for a material name.
///
/// Core holds the name as free text, so the match is by the concept's English label,
/// case and surrounding blanks aside, with the plain variants of it (a hyphen for the
/// label's dash, `barite` for `baryte`, `battery-grade nickel`). A name is never matched
/// to a concept that means something else: plain `nickel` is not the model's
/// battery-grade nickel, and `rare earth elements` is neither its heavy nor its light
/// concept, so such a name is refused. `natural graphite` is the model's `graphite`: the
/// model has one graphite concept, and the material it lists is the natural one.
pub(super) fn critical_raw_material(name: &str) -> Result<String, ProjectionError> {
    let notation = match name.trim().to_ascii_lowercase().as_str() {
        "antimony" => "antimony",
        "arsenic" => "arsenic",
        "baryte" | "barite" => "baryte",
        "bauxite/alumina/aluminium" => "bauxiteAluminaAluminium",
        "beryllium" => "beryllium",
        "bismuth" => "bismuth",
        "boron" => "boron",
        "cobalt" => "cobalt",
        "coking coal" => "cokingCoal",
        "copper" => "copper",
        "feldspar" => "feldspar",
        "fluorspar" => "fluorspar",
        "gallium" => "gallium",
        "germanium" => "germanium",
        "graphite" | "natural graphite" => "graphite",
        "hafnium" => "hafnium",
        "heavy rare earth elements" => "heavyRareEarthElements",
        "helium" => "helium",
        "light rare earth elements" => "lightRareEarthElements",
        "lithium" => "lithium",
        "magnesium" => "magnesium",
        "manganese" => "manganese",
        "nickel – battery grade" | "nickel - battery grade" | "battery-grade nickel" => {
            "nickelBatteryGrade"
        }
        "niobium" => "niobium",
        "phosphate rock" => "phosphateRock",
        "phosphorus" => "phosphorus",
        "platinum group metals" | "platinum-group metals" => "platinumGroupMetals",
        "scandium" => "scandium",
        "silicon metal" => "siliconMetal",
        "strontium" => "strontium",
        "tantalum" => "tantalum",
        "titanium metal" => "titaniumMetal",
        "tungsten" => "tungsten",
        "vanadium" => "vanadium",
        _ => {
            return Err(ProjectionError::UnmappedMaterial {
                name: name.to_owned(),
            });
        }
    };
    Ok(format!("{CORE_VOCABS}critical-raw-material#{notation}"))
}

/// The granularity concept's notation. A level this build does not name is refused.
pub(super) fn granularity_notation(level: Granularity) -> Result<&'static str, ProjectionError> {
    match level {
        Granularity::Model => Ok("model"),
        Granularity::Batch => Ok("batch"),
        Granularity::Item => Ok("item"),
        _ => Err(ProjectionError::UnmappedValue {
            element: "granularity",
        }),
    }
}

/// The granularity concept.
pub(super) fn granularity(level: Granularity) -> Result<String, ProjectionError> {
    Ok(format!(
        "{CORE_VOCABS}granularity-level#{}",
        granularity_notation(level)?
    ))
}

/// The model's two instance statuses. Only a published passport is valid; every
/// other state, including a draft, is not.
pub(super) fn instance_status(status: &PassportStatus) -> String {
    let notation = match status {
        PassportStatus::Published => "validStatus",
        _ => "invalidStatus",
    };
    format!("{CORE_VOCABS}instance-status#{notation}")
}
