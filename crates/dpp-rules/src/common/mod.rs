//! Cross-product group helper rules: country code validation, language tag syntax, unique product
//! identifier syntax, media type syntax, document integrity syntax, numeric utilities,
//! unit conversions, the dependency-free date key used for regulatory phase selection, and
//! the form in which a rule module lists the changes it schedules.

pub mod country;
pub mod date;
pub mod identifier;
pub mod integrity;
pub mod language;
pub mod media_type;
pub mod numeric;
pub mod schedule;
#[cfg(test)]
mod tests;
pub mod units;
