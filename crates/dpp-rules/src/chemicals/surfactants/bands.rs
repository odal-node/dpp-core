//! Surfactant content bands and their validation.

use alloc::{format, string::String};

/// The weight percentage ranges a detergent's label states its surfactants in: less than
/// 5 %, 5 % or over but less than 15 %, 15 % or over but less than 30 %, and 30 % and more.
///
/// ✅ COMPLIANCE-PIN: EU 2026/405, Annex V Part A, point 1(h)(i) (OJ L, 2026/405,
/// 2.3.2026), read on 2026-12-23.
pub const SURFACTANT_BANDS: &[&str] = &["<5%", "5-15%", "15-30%", ">=30%"];

/// A surfactant entry for validation.
///
/// Whether the surfactant is biodegradable is not part of it. Art. 4(1) of Regulation (EU)
/// 2026/405 requires that from 23 September 2029, and Art. 4(2) exempts active substances
/// used as disinfectants, which a passport does not state. A surfactant declared not to be
/// biodegradable is therefore one to look at, and no mistake in the data.
///
/// ✅ COMPLIANCE-PIN: EU 2026/405, Art. 4(1) and (2) and the date of application (OJ L,
/// 2026/405, 2.3.2026), read on 2026-12-23.
#[derive(Debug, Clone, Copy)]
pub struct SurfactantInput<'a> {
    pub name: &'a str,
    pub concentration_band: &'a str,
    pub cas_number: Option<&'a str>,
}

/// Whether a concentration band is one of the EU-standard [`SURFACTANT_BANDS`].
#[must_use]
pub fn surfactant_band_valid(band: &str) -> bool {
    SURFACTANT_BANDS.contains(&band)
}

/// Validate a detergent surfactant list: non-empty, each entry named and its band valid.
pub fn validate_surfactants(surfactants: &[SurfactantInput<'_>]) -> Result<(), String> {
    if surfactants.is_empty() {
        return Err(String::from("surfactants must not be empty"));
    }
    for (i, s) in surfactants.iter().enumerate() {
        if s.name.is_empty() {
            return Err(format!("surfactants[{i}]: name must not be empty"));
        }
        if !surfactant_band_valid(s.concentration_band) {
            return Err(format!(
                "surfactants[{i}]: concentration_band '{}' must be one of <5%, 5-15%, 15-30%, >=30%",
                s.concentration_band
            ));
        }
    }
    Ok(())
}
