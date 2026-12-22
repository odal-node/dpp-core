//! The discloser's wording for the lines of a disclosure, as it is sent and received.
//!
//! - [`entry`] — [`LineDescription`], the wording of one line.
//! - [`list`] — [`line_descriptions`], which reads a list of them into the map
//!   [`aggregate`](super::aggregate) takes, and [`line_description_list`], which writes
//!   the map as a list.
//! - [`error`] — [`LineDescriptionError`], why a list was refused.

pub mod entry;
pub mod error;
pub mod list;

pub use entry::LineDescription;
pub use error::LineDescriptionError;
pub use list::{line_description_list, line_descriptions};
