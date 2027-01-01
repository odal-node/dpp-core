//! A code and the word an earlier version had for it are read alike and written back apart.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::super::*;

/// Each value of one list with its code, against what its earlier words say.
fn both_words_are_kept<C>(codes: &[(C, &str)])
where
    C: EarlierWords + Serialize + DeserializeOwned + std::fmt::Debug,
{
    let read = |word: &str| serde_json::from_value::<AsWritten<C>>(json!(word));
    let written = |value: AsWritten<C>| serde_json::to_value(value).expect("serialises");
    for (value, code) in codes {
        assert_eq!(written((*value).into()), json!(code), "a new one is a code");
        let by_code = read(code).expect("a code is read");
        assert_eq!(by_code.value(), *value);
        assert_eq!(written(by_code), json!(code));
    }
    for (value, word) in C::EARLIER_WORDS {
        assert!(codes.iter().all(|(_, code)| code != word), "{word}");
        let by_word = read(word).expect("an earlier word is read");
        assert_eq!(by_word.value(), *value);
        assert_eq!(written(by_word), json!(word), "it is written back");
        assert_eq!(AsWritten::earlier(*value), by_word, "and can be stated");
    }
    let has_a_word = |value: &C| C::EARLIER_WORDS.iter().any(|(code, _)| code == value);
    for (value, code) in codes.iter().filter(|(value, _)| !has_a_word(value)) {
        assert_eq!(
            written(AsWritten::earlier(*value)),
            json!(code),
            "the same word"
        );
    }
    for unknown in ["", "Original", "none"] {
        assert!(read(unknown).is_err(), "{unknown}");
    }
    assert!(serde_json::from_value::<AsWritten<C>>(Value::Null).is_err());
}

#[test]
fn a_status_is_a_code_or_the_word_it_was_signed_with() {
    both_words_are_kept(&[
        (BatteryStatus::Original, "original"),
        (BatteryStatus::Repurposed, "repurposed"),
        (BatteryStatus::ReUsed, "reused"),
        (BatteryStatus::Remanufactured, "remanufactured"),
        (BatteryStatus::Waste, "waste"),
    ]);
}

#[test]
fn a_symbol_is_a_code_or_the_word_it_was_signed_with() {
    both_words_are_kept(&[
        (HazardSymbol::Cadmium, "cadmiumSymbol"),
        (HazardSymbol::Lead, "leadSymbol"),
    ]);
}

#[test]
fn a_unit_is_a_code_or_the_word_it_was_signed_with() {
    both_words_are_kept(&[
        (HistogramRangeUnit::Celsius, "degreeCelsius"),
        (HistogramRangeUnit::Percent, "percent"),
    ]);
    both_words_are_kept(&[
        (HistogramValueUnit::Hours, "hour"),
        (HistogramValueUnit::Percent, "percent"),
    ]);
}
