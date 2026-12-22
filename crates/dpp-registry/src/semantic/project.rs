//! [`project_battery`] — a battery passport projected into the Commission's battery model.

use dpp_domain::{Passport, ProductGroupData};

use super::draft::Draft;
use super::{
    BatteryProjection, ProjectionError, Subgroup, envelope, public_level, restricted_level,
};

/// Project a battery passport into the Commission's battery model.
///
/// The result has one document per access level for the battery's subgroup, and
/// lists every Commission element the documents do not carry, with its reason. A
/// value the passport does not state is never filled in.
///
/// Read-only: the passport is not changed, and its stored form does not move.
///
/// # Errors
///
/// - [`ProjectionError::NotABattery`] when the passport carries no typed battery data.
/// - [`ProjectionError::NoSubgroup`] for a portable or starting-lighting-ignition
///   battery.
/// - [`ProjectionError::UnmappedChemistry`], [`ProjectionError::UnmappedCountry`] and
///   [`ProjectionError::UnmappedMaterial`] for a value that has no concept in the
///   model's code lists.
pub fn project_battery(passport: &Passport) -> Result<BatteryProjection, ProjectionError> {
    let Some(ProductGroupData::Battery(battery)) = passport.product_group_data.as_ref() else {
        return Err(ProjectionError::NotABattery);
    };
    let subgroup = Subgroup::of(&battery.battery_type)?;
    let mut draft = Draft::new();
    envelope::emit(&mut draft, passport, battery)?;
    public_level::emit(&mut draft, passport, battery, subgroup)?;
    restricted_level::emit(&mut draft, battery, subgroup)?;
    Ok(draft.finish(subgroup))
}
