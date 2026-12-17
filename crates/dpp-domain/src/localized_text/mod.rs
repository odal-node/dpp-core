//! Text keyed by language, shared by every product group that states a text in more than one.

mod error;
mod localized;
#[cfg(test)]
mod tests;

pub use error::LocalizedTextError;
pub use localized::LocalizedText;
