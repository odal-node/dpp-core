//! Shared fixture builders for this crate's own unit tests.
//!
//! Every one of `Passport`/`BatteryData`/`TextileData` has 20+ fields, and
//! before this module each test file hand-rolled its own full struct literal
//! — a new field silently doesn't get set at whichever call sites nobody
//! remembered to update. Build fixtures via struct-update syntax instead:
//! `Passport { product_name: "X".into(), ..sample_passport() }`.

mod battery;
mod passport;
mod readers;
mod textile;
mod unsold_goods;

pub(crate) use battery::*;
pub(crate) use passport::*;
pub(crate) use readers::*;
pub(crate) use textile::*;
pub(crate) use unsold_goods::*;
