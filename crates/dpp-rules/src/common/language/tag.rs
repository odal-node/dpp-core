//! The localised language tag: a language, a hyphen and a country, in canonical case.
//
// LAYOUT-DEVIATION: rule 15 counts users among a bucket's siblings inside one crate; this check's user is `dpp-domain`, and the sharing is across crates, like `identifier`'s.

use alloc::string::String;

use super::language_code_valid;
use crate::common::country::country_code_valid;

/// Why a candidate language tag is not one.
///
/// Three variants rather than a `bool` because a caller names the part that failed: a tag
/// with no country is mended by adding one, and a code that is not assigned by choosing
/// another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguageTagRejection {
    /// The tag is not two ASCII letters, a hyphen and two ASCII letters. A bare language
    /// (`en`), a tag with a script or a variant (`zh-Hant-TW`, `en-GB-oxendict`), a
    /// different separator (`EN_IE`), a longer or shorter subtag and a letter outside
    /// ASCII all land here.
    Shape,
    /// The first half has the shape of a language and is not an assigned ISO 639-1 code,
    /// or is a withdrawn one (`zz`, `iw`).
    Language,
    /// The second half has the shape of a country and is not an assigned ISO 3166-1 alpha-2
    /// code. `UK` and `EU` are reserved and not assigned, so they land here.
    Country,
}

/// A localised language tag in canonical case: the language in lower case, a hyphen, and
/// the country in upper case, such as `en-IE`.
///
/// The tag is read **without regard to letter case**, since a language tag is not case-sensitive,
/// and written in one form, so that two spellings of one tag cannot be stored as two. Both
/// halves are checked against the codes ISO assigns: the language against the ISO 639-1
/// table of [`language_code_valid`], and the country against the ISO 3166-1 alpha-2 table
/// of [`country_code_valid`]. Nothing is looked up that the tables do not hold.
///
/// This is the form the European Commission's semantic model for batteries (version 1.0.0)
/// keys its multi-language values by, a pattern of two letters, a hyphen and two letters, and
/// the form EN 18223 gives the language of a related resource. A tag with a script, a variant
/// or no country is refused, not rewritten.
///
/// # Errors
///
/// [`LanguageTagRejection`], naming the part that fails.
pub fn canonical_language_tag(tag: &str) -> Result<String, LanguageTagRejection> {
    let bytes = tag.as_bytes();
    let well_formed = bytes.len() == 5
        && bytes[2] == b'-'
        && [0, 1, 3, 4].iter().all(|&i| bytes[i].is_ascii_alphabetic());
    if !well_formed {
        return Err(LanguageTagRejection::Shape);
    }
    // Every byte is ASCII, so each slice is on a character boundary.
    let language = tag[..2].to_ascii_lowercase();
    let country = tag[3..].to_ascii_uppercase();
    if !language_code_valid(&language) {
        return Err(LanguageTagRejection::Language);
    }
    if !country_code_valid(&country) {
        return Err(LanguageTagRejection::Country);
    }
    let mut canonical = language;
    canonical.push('-');
    canonical.push_str(&country);
    Ok(canonical)
}
