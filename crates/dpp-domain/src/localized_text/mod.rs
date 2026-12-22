//! Text keyed by language, shared by every product group that states a text in more than one.

mod error;
mod localized;
mod mark;
#[cfg(test)]
mod tests;

pub use error::{LanguageMapMarkError, LocalizedTextError};
pub use localized::LocalizedText;
pub use mark::marks_language_map;
