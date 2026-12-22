//! The syntax of a localised language tag, a two-letter ISO 639-1 language and a two-letter
//! ISO 3166-1 country, joined by a hyphen: `en-IE`.

mod iso639_1;
mod tag;
#[cfg(test)]
mod tests;

pub use iso639_1::*;
pub use tag::*;
