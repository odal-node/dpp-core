//! [`ProjectionError`] — why a battery passport cannot be projected at all.

use std::fmt;

/// A battery passport the projection refuses.
///
/// A refusal is for a value the projection cannot translate without guessing. A
/// value core does not hold is not a refusal: that element is left out and
/// listed, see [`Omitted`](super::Omitted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectionError {
    /// The passport carries no battery product group data.
    NotABattery,
    /// The battery category has no subgroup in the model. Portable and
    /// starting-lighting-ignition batteries are not among the three subgroups.
    NoSubgroup {
        /// The category's wire name, e.g. `portable`.
        category: &'static str,
    },
    /// A chemistry code the model's battery-chemistry code list has no concept for.
    UnmappedChemistry {
        /// The code as this build spells it, e.g. `solid-state`.
        code: &'static str,
    },
    /// A country code that is not an officially assigned ISO 3166-1 alpha-2 code,
    /// or has no alpha-3 form to convert to.
    UnmappedCountry {
        /// The code as written in the passport.
        code: String,
    },
    /// A critical raw material name the model's code list has no concept for.
    UnmappedMaterial {
        /// The name as written in the passport.
        name: String,
    },
    /// The passport states a level other than the one the act fixes for batteries.
    /// The act's level is the one the registry holds the passport to, so the
    /// projection does not state the passport's instead.
    GranularityContradictsAct {
        /// The level the passport states, e.g. `batch`.
        stated: &'static str,
        /// The level the act fixes for batteries, e.g. `item`.
        fixed: &'static str,
    },
    /// A value of a non-exhaustive type this build has no mapping for.
    UnmappedValue {
        /// The passport field the value came from.
        element: &'static str,
    },
}

impl fmt::Display for ProjectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotABattery => f.write_str("the passport carries no battery product group data"),
            Self::NoSubgroup { category } => write!(
                f,
                "a `{category}` battery has no subgroup in the Commission battery model"
            ),
            Self::UnmappedChemistry { code } => write!(
                f,
                "chemistry `{code}` has no concept in the Commission battery-chemistry code list"
            ),
            Self::UnmappedCountry { code } => write!(
                f,
                "`{code}` is not a country with an ISO 3166-1 alpha-3 form"
            ),
            Self::UnmappedMaterial { name } => write!(
                f,
                "critical raw material `{name}` has no concept in the Commission code list"
            ),
            Self::GranularityContradictsAct { stated, fixed } => write!(
                f,
                "the passport states `{stated}` granularity, but the act fixes `{fixed}` for batteries"
            ),
            Self::UnmappedValue { element } => {
                write!(f, "`{element}` holds a value this build does not map")
            }
        }
    }
}

impl std::error::Error for ProjectionError {}
