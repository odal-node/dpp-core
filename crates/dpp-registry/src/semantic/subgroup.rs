//! [`Subgroup`] — the three battery subgroups the Commission's model publishes.

use dpp_domain::BatteryType;

use super::ProjectionError;

/// A battery subgroup of the Commission's model: electric vehicle, industrial, or
/// light means of transport.
///
/// The subgroup follows from the battery category, so a passport has exactly one.
/// Portable and starting-lighting-ignition batteries are in no subgroup and are
/// refused by [`Subgroup::of`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Subgroup {
    /// Electric vehicle batteries (`evb`).
    Evb,
    /// Industrial batteries (`ind`).
    Ind,
    /// Light means of transport batteries (`lmt`).
    Lmt,
}

impl Subgroup {
    /// The subgroup's key in the model's file names: `evb`, `ind` or `lmt`.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Evb => "evb",
            Self::Ind => "ind",
            Self::Lmt => "lmt",
        }
    }

    /// The subgroup a battery category belongs to.
    ///
    /// # Errors
    ///
    /// [`ProjectionError::NoSubgroup`] for a portable or starting-lighting-ignition
    /// battery, which the model does not cover.
    pub fn of(category: &BatteryType) -> Result<Self, ProjectionError> {
        match category {
            BatteryType::Ev => Ok(Self::Evb),
            BatteryType::Industrial => Ok(Self::Ind),
            BatteryType::Lmt => Ok(Self::Lmt),
            other => Err(ProjectionError::NoSubgroup {
                category: other.wire_str(),
            }),
        }
    }
}
