//! [`ProjectionError`] — why a battery passport cannot be projected at all.

/// A battery passport the projection refuses.
///
/// A refusal is for a value the projection cannot translate without guessing. A
/// value core does not hold is not a refusal: that element is left out and
/// listed, see [`Omitted`](super::Omitted).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    /// The passport carries no typed battery product group data.
    #[error("the passport carries no battery product group data")]
    NotABattery,
    /// The battery category has no subgroup in the model. Portable and
    /// starting-lighting-ignition batteries are not among the three subgroups.
    #[error("a `{category}` battery has no subgroup in the Commission battery model")]
    NoSubgroup {
        /// The category's wire name, e.g. `portable`.
        category: &'static str,
    },
    /// A chemistry code the model's battery-chemistry code list has no concept for.
    #[error("chemistry `{code}` has no concept in the Commission battery-chemistry code list")]
    UnmappedChemistry {
        /// The code as this build spells it, e.g. `solid-state`.
        code: &'static str,
    },
    /// A country code that is not an officially assigned ISO 3166-1 alpha-2 code,
    /// or has no alpha-3 form to convert to.
    #[error("`{code}` is not a country with an ISO 3166-1 alpha-3 form")]
    UnmappedCountry {
        /// The code as written in the passport.
        code: String,
    },
    /// A critical raw material name the model's code list has no concept for.
    #[error("critical raw material `{name}` has no concept in the Commission code list")]
    UnmappedMaterial {
        /// The name as written in the passport.
        name: String,
    },
    /// The passport states a level other than the one the act fixes for batteries.
    /// The act's level is the one the registry holds the passport to, so the
    /// projection does not state the passport's instead.
    #[error(
        "the passport states `{stated}` granularity, but the act fixes `{fixed}` for batteries"
    )]
    GranularityContradictsAct {
        /// The level the passport states, e.g. `batch`.
        stated: &'static str,
        /// The level the act fixes for batteries, e.g. `item`.
        fixed: &'static str,
    },
    /// A value of a non-exhaustive type this build has no mapping for.
    #[error("`{element}` holds a value this build does not map")]
    UnmappedValue {
        /// The passport field the value came from.
        element: &'static str,
    },
}
