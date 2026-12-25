//! [`build_aas_from_passport`] — the primary entry point mapping a passport to
//! a complete AAS shell + submodels.

mod environment;
mod text;

pub use environment::*;
pub(crate) use text::refuse_unwritable;
