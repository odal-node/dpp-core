//! ISO 639-1 two-letter language codes.
//
// LAYOUT-DEVIATION: rule 15 counts users among a bucket's siblings inside one crate; this check's user is `dpp-domain`, and the sharing is across crates, like `identifier`'s.

/// The two-letter ISO 639-1 language codes this crate accepts, sorted for binary search.
///
/// **What it holds:** the 183 codes ISO 639-1 assigns to a language, in lower case. **What
/// it leaves out:** the five codes the registration authority withdrew in favour of another
/// (`in` for `id`, `iw` for `he`, `ji` for `yi`, `jw` for `jv` and `mo` for `ro`); `sh`,
/// the code for Serbo-Croatian, which `hr`, `sr` and `bs` replace; and `bh`, Bihari
/// languages, deprecated in 2021 in favour of the three-letter ISO 639-2 code `bih`, which
/// a two-letter tag cannot carry. A tag that names one of them is refused, and the tag of
/// its successor, where it has one, is the one to store.
///
/// **A code in this table stays in it**, also when the authority withdraws it later. A stored or
/// signed passport may carry it, and a passport is read against this table: without the code, its
/// product group data could no longer be read as typed data.
///
/// This is a table built by hand and meant to be checked against the registration
/// authority's list, which is the source of record: this crate downloads nothing. Kept as a
/// `const` so it stays `no_std` and free of dependencies.
pub(super) const ISO_639_1: &[&str] = &[
    "aa", "ab", "ae", "af", "ak", "am", "an", "ar", "as", "av", "ay", "az", "ba", "be", "bg", "bi",
    "bm", "bn", "bo", "br", "bs", "ca", "ce", "ch", "co", "cr", "cs", "cu", "cv", "cy", "da", "de",
    "dv", "dz", "ee", "el", "en", "eo", "es", "et", "eu", "fa", "ff", "fi", "fj", "fo", "fr", "fy",
    "ga", "gd", "gl", "gn", "gu", "gv", "ha", "he", "hi", "ho", "hr", "ht", "hu", "hy", "hz", "ia",
    "id", "ie", "ig", "ii", "ik", "io", "is", "it", "iu", "ja", "jv", "ka", "kg", "ki", "kj", "kk",
    "kl", "km", "kn", "ko", "kr", "ks", "ku", "kv", "kw", "ky", "la", "lb", "lg", "li", "ln", "lo",
    "lt", "lu", "lv", "mg", "mh", "mi", "mk", "ml", "mn", "mr", "ms", "mt", "my", "na", "nb", "nd",
    "ne", "ng", "nl", "nn", "no", "nr", "nv", "ny", "oc", "oj", "om", "or", "os", "pa", "pi", "pl",
    "ps", "pt", "qu", "rm", "rn", "ro", "ru", "rw", "sa", "sc", "sd", "se", "sg", "si", "sk", "sl",
    "sm", "sn", "so", "sq", "sr", "ss", "st", "su", "sv", "sw", "ta", "te", "tg", "th", "ti", "tk",
    "tl", "tn", "to", "tr", "ts", "tt", "tw", "ty", "ug", "uk", "ur", "uz", "ve", "vi", "vo", "wa",
    "wo", "xh", "yi", "yo", "za", "zh", "zu",
];

/// ISO 639-1: two lowercase ASCII letters that are an assigned language code. Shape-only
/// candidates such as `zz` or `xx`, and the withdrawn codes `ISO_639_1` leaves out, are
/// rejected because they are not in the table.
#[must_use]
pub fn language_code_valid(code: &str) -> bool {
    code.len() == 2
        && code.bytes().all(|b| b.is_ascii_lowercase())
        && ISO_639_1.binary_search(&code).is_ok()
}
