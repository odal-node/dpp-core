//! What [`language_code_valid`] accepts: the assigned ISO 639-1 codes, in lower case.

use super::super::*;

#[test]
fn assigned_codes_are_accepted() {
    for code in [
        "en", "de", "fr", "ga", "mt", "sv", "zh", "bg", "el", "hr", "sr", "bs",
    ] {
        assert!(
            language_code_valid(code),
            "{code} is an assigned ISO 639-1 code"
        );
    }
}

#[test]
fn the_official_languages_of_the_union_are_all_held() {
    // The 24 official languages of the European Union, by their ISO 639-1 codes.
    for code in [
        "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "ga", "hr", "hu", "it", "lt",
        "lv", "mt", "nl", "pl", "pt", "ro", "sk", "sl", "sv",
    ] {
        assert!(language_code_valid(code), "{code}");
    }
}

#[test]
fn the_table_holds_183_codes() {
    assert_eq!(ISO_639_1.len(), 183);
}

#[test]
fn well_formed_but_unassigned_codes_are_rejected() {
    // Correct shape, not assigned => must be rejected.
    for code in ["zz", "xx", "qq", "ww", "yy", "zy"] {
        assert!(!language_code_valid(code), "{code} is not an assigned code");
    }
}

#[test]
fn withdrawn_and_deprecated_codes_are_rejected() {
    // Withdrawn in favour of `id`, `he`, `yi`, `jv` and `ro`.
    for code in ["in", "iw", "ji", "jw", "mo"] {
        assert!(!language_code_valid(code), "{code} is withdrawn");
    }
    // Serbo-Croatian, replaced by `hr`, `sr` and `bs`.
    assert!(!language_code_valid("sh"));
    // Bihari languages, deprecated in 2021 in favour of the three-letter `bih`.
    assert!(!language_code_valid("bh"));
    for successor in ["id", "he", "yi", "jv", "ro", "hr", "sr", "bs"] {
        assert!(language_code_valid(successor), "{successor}");
    }
}

#[test]
fn a_code_is_two_lowercase_ascii_letters() {
    for code in [
        "", "e", "EN", "En", "eN", "eng", "en ", " en", "e1", "é", "éé", "en\n",
    ] {
        assert!(!language_code_valid(code), "{code:?}");
    }
}

#[test]
fn table_is_sorted_for_binary_search() {
    assert!(ISO_639_1.windows(2).all(|w| w[0] < w[1]));
    assert!(
        ISO_639_1
            .iter()
            .all(|code| code.len() == 2 && code.bytes().all(|b| b.is_ascii_lowercase()))
    );
}
