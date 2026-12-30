//! The carbon footprint a passport may state.

use super::common::make_passport;
use crate::product_group::CarbonFootprint;

/// Nothing in the act rules out a product whose footprint is counted as nothing.
#[test]
fn validate_accepts_a_footprint_of_zero() {
    let mut p = make_passport();
    p.co2e_per_unit = Some(CarbonFootprint::from_kg(0.0));
    p.validate().expect("zero is not negative");
}
