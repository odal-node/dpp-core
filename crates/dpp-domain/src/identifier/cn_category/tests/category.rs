//! CN category parsing: chapter, heading, and what is refused.

use super::super::CnCategory;

#[test]
fn a_two_digit_chapter_parses() {
    assert_eq!(CnCategory::parse("62").unwrap().as_str(), "62");
}

#[test]
fn a_four_digit_heading_parses() {
    assert_eq!(CnCategory::parse("6203").unwrap().as_str(), "6203");
}

/// A read does not check the text, and `chapter` once cut two bytes off whatever it held.
#[test]
fn a_text_with_no_chapter_in_it_does_not_panic() {
    for (text, chapter) in [
        ("6203", "62"),
        ("", ""),
        ("6", "6"),
        ("€", "€"),
        ("6ä", "6ä"),
        ("6äx", "6ä"),
        ("€uro", "€u"),
    ] {
        let read: CnCategory = serde_json::from_value(text.into()).unwrap();
        assert_eq!(read.chapter(), chapter);
    }
}

#[test]
fn a_full_commodity_code_is_not_a_category() {
    assert!(CnCategory::parse("62034231").is_err());
}

#[test]
fn a_category_is_written_as_its_digits() {
    assert_eq!(CnCategory::parse("6203").unwrap().to_string(), "6203");
}
