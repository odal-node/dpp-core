//! What [`canonical_language_tag`] accepts: a two-letter ISO 639-1 language and a two-letter
//! ISO 3166-1 country, in any letter case, written in one.

use super::super::*;

#[test]
fn a_tag_comes_out_in_canonical_case() {
    for (given, canonical) in [
        ("en-IE", "en-IE"),
        ("en-ie", "en-IE"),
        ("EN-IE", "en-IE"),
        ("eN-iE", "en-IE"),
        ("de-AT", "de-AT"),
        ("ga-IE", "ga-IE"),
        ("fr-FR", "fr-FR"),
        ("zh-TW", "zh-TW"),
    ] {
        assert_eq!(
            canonical_language_tag(given).as_deref(),
            Ok(canonical),
            "{given}"
        );
    }
}

#[test]
fn a_tag_without_a_country_or_with_more_than_two_parts_is_refused() {
    for tag in [
        "en",
        "EN",
        "en-",
        "-IE",
        "en-GB-oxendict",
        "zh-Hant-TW",
        "zh-Hant",
        "en-001",
        "es-419",
        "sr-Latn-RS",
        "i-klingon",
        "",
    ] {
        assert_eq!(
            canonical_language_tag(tag),
            Err(LanguageTagRejection::Shape),
            "{tag:?}"
        );
    }
}

#[test]
fn another_separator_or_a_stray_character_is_refused() {
    for tag in [
        "EN_IE",
        "en_IE",
        "en IE",
        "en.IE",
        "en/IE",
        " en-IE",
        "en-IE ",
        "en-IE\n",
        "e1-IE",
        "en-I1",
        "en--IE",
        "en-IÉ",
        "éé-IE",
        "en-ÉÉ",
        "\u{ff45}\u{ff4e}-IE",
    ] {
        assert_eq!(
            canonical_language_tag(tag),
            Err(LanguageTagRejection::Shape),
            "{tag:?}"
        );
    }
}

#[test]
fn a_language_that_is_not_assigned_is_refused() {
    for tag in [
        "zz-IE", "ZZ-IE", "xx-DE", "iw-IL", "in-ID", "ji-IL", "jw-ID", "mo-MD", "sh-RS",
    ] {
        assert_eq!(
            canonical_language_tag(tag),
            Err(LanguageTagRejection::Language),
            "{tag:?}"
        );
    }
}

#[test]
fn a_country_that_is_not_assigned_is_refused() {
    // `UK` is exceptionally reserved for the United Kingdom, and `EU` for the Union:
    // neither is an assigned ISO 3166-1 code, and `GB` is the code for the United Kingdom.
    for tag in [
        "en-ZZ", "en-zz", "en-UK", "en-uk", "en-EU", "de-XX", "fr-QZ",
    ] {
        assert_eq!(
            canonical_language_tag(tag),
            Err(LanguageTagRejection::Country),
            "{tag:?}"
        );
    }
    assert_eq!(canonical_language_tag("en-GB").as_deref(), Ok("en-GB"));
}

#[test]
fn the_language_is_judged_before_the_country() {
    assert_eq!(
        canonical_language_tag("zz-ZZ"),
        Err(LanguageTagRejection::Language)
    );
}

#[test]
fn a_canonical_tag_is_its_own_canonical_form() {
    for tag in ["en-IE", "de-AT", "mt-MT", "ga-IE"] {
        let once = canonical_language_tag(tag).expect("a tag");
        assert_eq!(canonical_language_tag(&once).as_deref(), Ok(tag));
    }
}
