//! The Commission's battery model, projected from a battery passport.
//!
//! The EU registry checks a battery passport against the *DPP Registry – Semantic
//! Data Artifacts* 1.0.0 model. That model is plain JSON: its keys are the concepts'
//! notations, its code-list values are concept IRIs, and it is judged one document
//! per subgroup and access level. A core battery passport is in neither shape, so
//! this module translates it.
//!
//! # What is translated, and what is not
//!
//! The projection never invents data. An element core does not hold is left out of
//! its document and listed in [`BatteryProjection::omitted`] with the reason. A value
//! core holds in a form the model cannot take, with no faithful conversion, is
//! refused with a [`ProjectionError`]. The two outcomes are kept apart on purpose:
//! a refusal says the passport cannot be expressed at all, an omission says which
//! parts of it are not yet stated.
//!
//! The model's text fields are keyed by language tag, and core stores that text as a
//! [`LocalizedText`](dpp_domain::LocalizedText), so each is emitted as the object from tag to
//! text it holds. A text a passport states only as plain text records no language, and the
//! element is omitted with a reason that says so, not tagged with a guess.
//!
//! Core's stored passports, their schemas and their native model do not change.
//! This module only reads them.

mod access_level;
mod battery_projection;
mod country;
mod draft;
mod envelope;
mod error;
mod omitted;
mod project;
mod public_level;
mod restricted_level;
mod subgroup;
#[cfg(test)]
mod tests;
mod values;
mod vocabulary;

pub use access_level::AccessLevel;
pub use battery_projection::BatteryProjection;
pub use error::ProjectionError;
pub use omitted::Omitted;
pub use project::project_battery;
pub use subgroup::Subgroup;
