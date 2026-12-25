//! Tests of the `element_string` module.

use super::super::super::error::DigitalLinkError;
use super::super::super::link::DigitalLink;
use super::super::*;

/// A valid GTIN-14 used throughout; its check digit is correct.
const GTIN: &str = "09506000134352";

#[test]
fn reads_a_predefined_length_ai_without_a_separator() {
    let parsed = ElementString::parse(&format!("01{GTIN}")).expect("parses");
    assert_eq!(parsed.gtin.map(|g| g.to_string()), Some(GTIN.to_owned()));
    assert!(parsed.other.is_empty());
}

/// The realistic scan: symbology identifier, a pre-defined-length GTIN with
/// no separator after it, a variable serial ended by FNC1, and a variable
/// batch ended by the input.
#[test]
fn reads_a_full_scan() {
    let parsed =
        ElementString::parse(&format!("]d201{GTIN}2112345\u{1D}10BATCH01")).expect("parses");

    assert_eq!(parsed.symbology.as_deref(), Some("]d2"));
    assert_eq!(parsed.gtin.map(|g| g.to_string()), Some(GTIN.to_owned()));
    assert_eq!(parsed.serial.as_deref(), Some("12345"));
    assert_eq!(parsed.batch.as_deref(), Some("BATCH01"));
}

/// The variant has a field of its own, and is not among what was left unmodelled.
#[test]
fn reads_the_consumer_product_variant() {
    let parsed = ElementString::parse(&format!("01{GTIN}22V-2")).expect("parses");
    assert_eq!(parsed.variant.as_deref(), Some("V-2"));
    assert!(parsed.other.is_empty(), "{:?}", parsed.other);
}

/// The whole point of reading lengths from GS1's dictionary. `21` is
/// variable, so its value runs to the separator; a parser that treated it as
/// fixed would truncate the serial and read the remainder as an AI.
#[test]
fn a_variable_value_runs_to_the_separator_not_a_fixed_width() {
    let parsed =
        ElementString::parse(&format!("01{GTIN}21SN-0000000001\u{1D}10B1")).expect("parses");
    assert_eq!(parsed.serial.as_deref(), Some("SN-0000000001"));
    assert_eq!(parsed.batch.as_deref(), Some("B1"));
}

/// An AI this crate does not model as a typed field is still returned.
/// Silently dropping data read off a physical product is the dangerous
/// failure, not the noisy one.
#[test]
fn keeps_unmodelled_ais_rather_than_dropping_them() {
    // 17 is a pre-defined-length date (N6), so no separator follows it.
    let parsed = ElementString::parse(&format!("01{GTIN}17260821")).expect("parses");
    assert_eq!(parsed.other, vec![("17".to_owned(), "260821".to_owned())]);
}

/// Four-digit AIs are read as four digits, from the same prefix rule.
#[test]
fn reads_a_four_digit_ai() {
    let parsed = ElementString::parse(&format!("01{GTIN}3103000123")).expect("parses");
    assert_eq!(parsed.other, vec![("3103".to_owned(), "000123".to_owned())]);
}

#[test]
fn rejects_an_unassigned_ai() {
    let err = ElementString::parse("05SOMETHING").expect_err("05 is unassigned");
    assert!(
        matches!(err, DigitalLinkError::UnknownApplicationIdentifier(_)),
        "got {err:?}"
    );
}

#[test]
fn rejects_a_truncated_predefined_length_value() {
    let err = ElementString::parse("010950600013").expect_err("GTIN is short");
    assert!(
        matches!(err, DigitalLinkError::TrailingUnpairedSegment(_)),
        "got {err:?}"
    );
}

#[test]
fn rejects_an_over_long_variable_value() {
    // AI 21 permits at most 20 characters.
    let err = ElementString::parse(&format!("01{GTIN}21{}", "X".repeat(21)))
        .expect_err("serial too long");
    assert!(
        matches!(err, DigitalLinkError::ValueTooLong { max_len: 20, .. }),
        "got {err:?}"
    );
}

/// Verdicts of GS1's own syntax engine on the same strings.
#[test]
fn an_optional_part_is_there_whole_or_not_at_all() {
    for whole in [
        "7007260101",
        "7007260101260131",
        "800826010112",
        "80082601011230",
        "8008260101123059",
        "423036",
        "423036056",
    ] {
        let read = ElementString::parse(&format!("01{GTIN}{whole}"));
        assert!(read.is_ok(), "{whole}: {read:?}");
    }
    // The length named is that of the whole value: six digits and six, three and three.
    for (part, whole) in [("7007260101260", 12), ("42303605", 6)] {
        let read = ElementString::parse(&format!("01{GTIN}{part}"));
        assert!(
            matches!(read, Err(DigitalLinkError::ValueTooShort { min_len, .. }) if min_len == whole),
            "{part}: {read:?}"
        );
    }
}

/// Also what GS1's syntax engine answers: the same value again is no contradiction,
/// and another value is refused, for an AI with a field of its own and for any other.
#[test]
fn an_ai_repeated_with_another_value_is_refused() {
    let read = ElementString::parse(&format!("01{GTIN}21A\u{1D}01{GTIN}21A\u{1D}99X\u{1D}99X"))
        .expect("nothing contradicts anything");
    assert_eq!(read.serial.as_deref(), Some("A"));
    assert_eq!(read.other, [("99".to_owned(), "X".to_owned())]);

    for (data, twice) in [
        (format!("01{GTIN}21A\u{1D}21B"), "21"),
        (format!("01{GTIN}0105901234123457"), "01"),
        (format!("01{GTIN}99A\u{1D}99B"), "99"),
    ] {
        let read = ElementString::parse(&data);
        assert!(
            matches!(&read, Err(DigitalLinkError::ConflictingValues { ai, .. }) if ai == twice),
            "{data}: {read:?}"
        );
    }
}

/// What is printed is what can be read, so a base that starts no Web URI is refused.
#[test]
fn a_link_is_built_only_on_a_base_it_can_be_read_from() {
    let data = ElementString::parse(&format!("01{GTIN}")).expect("a GTIN");
    for base in [
        "https://id.example.com",
        "https://id.example.com/",
        "https://e.com/a/b",
    ] {
        let link = data.to_digital_link(base).expect("a base").build();
        let read = DigitalLink::parse(&link).expect("what was built is read");
        assert_eq!(read.resolver_base, base.trim_end_matches('/'));
    }
    for base in [
        "",
        "id.example.com",
        "ftp://id.example.com",
        "https://",
        "https://user@id.example.com",
        "https://id.example.com?tenant=1",
        "https://id.example.com/a?b",
        "https://id.example.com/a#b",
        "https://id.example.com/a b",
        "https://id.example.com/01",
    ] {
        assert!(data.to_digital_link(base).is_err(), "{base:?}");
    }
}

#[test]
fn rejects_ai_21_without_a_requisite() {
    let err = ElementString::parse("21SN1").expect_err("AI 21 requires an associated AI");
    assert!(
        matches!(
            &err,
            DigitalLinkError::MissingRequiredApplicationIdentifier { ai, required }
                if ai == "21" && required == "01, 03, 8006"
        ),
        "got {err:?}"
    );
}

#[test]
fn rejects_ai_21_with_excluded_ai_235() {
    let err = ElementString::parse(&format!("01{GTIN}21SN1\u{1D}235T1"))
        .expect_err("AI 21 excludes AI 235");
    assert!(
        matches!(
            &err,
            DigitalLinkError::MutuallyExclusiveApplicationIdentifiers { ai, excluded }
                if ai == "21" && excluded == "235"
        ),
        "got {err:?}"
    );
}

#[test]
fn requires_every_ai_in_a_plus_group() {
    let err = ElementString::parse(&format!("01{GTIN}70041"))
        .expect_err("AI 7004 requires both 01 and 10");
    assert!(
        matches!(
            &err,
            DigitalLinkError::MissingRequiredApplicationIdentifier { ai, required }
                if ai == "7004" && required == "01+10"
        ),
        "got {err:?}"
    );

    ElementString::parse(&format!("01{GTIN}10LOT\u{1D}70041"))
        .expect("both members of the required group are present");
}

#[test]
fn requisite_patterns_match_ai_digits() {
    ElementString::parse(&format!("01{GTIN}350000000139201"))
        .expect("AI 3500 satisfies the 35nn requisite pattern for AI 3920");
}

#[test]
fn exclusion_patterns_match_other_ais_but_not_themselves() {
    ElementString::parse(&format!("01{GTIN}3500000001"))
        .expect("an AI does not exclude itself by matching 350n");

    let err = ElementString::parse(&format!("01{GTIN}35000000013501000001"))
        .expect_err("AI 3500 excludes AI 3501 via 350n");
    assert!(
        matches!(
            &err,
            DigitalLinkError::MutuallyExclusiveApplicationIdentifiers { ai, excluded }
                if ai == "3500" && excluded == "3501"
        ),
        "got {err:?}"
    );
}

/// `]` is outside CSET 82, so the URI reader refuses AI 21 whose value holds it.
/// The element string must refuse the same serial, and with the same error, or
/// it would build a link that the URI reader then rejects.
#[test]
fn refuses_a_serial_outside_cset_82() {
    let err =
        ElementString::parse("010950600013435221SN-000000]d01").expect_err("] is outside CSET 82");
    assert!(
        matches!(
            &err,
            DigitalLinkError::OutsideCset82 { code, character: ']' } if code == "21"
        ),
        "got {err:?}"
    );

    let err = DigitalLink::parse("https://id.example/01/09506000134352/21/SN-000000%5Dd01")
        .expect_err("the same serial, as a URI");
    assert!(
        matches!(
            &err,
            DigitalLinkError::OutsideCset82 { code, character: ']' } if code == "21"
        ),
        "got {err:?}"
    );
}

/// GS1 counts a pre-defined-length value in characters. Counting bytes cut AI 00
/// here at byte 18, inside the two-byte `é`, and panicked; now the eighteenth
/// character ends the value, and the digit set refuses the `é`.
#[test]
fn counts_a_pre_defined_length_value_in_characters_not_bytes() {
    let err = ElementString::parse("0012345678901234567é").expect_err("é is not a digit");
    assert!(
        matches!(
            &err,
            DigitalLinkError::OutsideCharset { code, character: 'é', .. } if code == "00"
        ),
        "got {err:?}"
    );
}

/// A bad check digit is caught here, not carried forward.
#[test]
fn validates_the_gtin_check_digit() {
    let err = ElementString::parse("0109506000134353").expect_err("check digit is wrong");
    assert!(
        matches!(err, DigitalLinkError::InvalidGtinCheckDigit { .. }),
        "got {err:?}"
    );
}

/// The conversion callers actually want, and it round-trips through the
/// URI parser this crate already had.
#[test]
fn converts_to_a_digital_link_and_round_trips() {
    let parsed =
        ElementString::parse(&format!("]d201{GTIN}2112345\u{1D}10BATCH01")).expect("parses");
    let link = parsed
        .to_digital_link("https://id.example.com")
        .expect("has a GTIN");

    let uri = link.build();
    let reparsed = DigitalLink::parse(&uri).expect("round-trips");
    assert_eq!(reparsed.gtin().unwrap().to_string(), GTIN);
    assert_eq!(reparsed.serial(), Some("12345"));
    assert_eq!(reparsed.batch(), Some("BATCH01"));
}

/// AI 235 is an alternative to AI 22, 10 and 21 on AI 01. AI 10 may appear with
/// AI 235 in the element string, but GS1 defines no link with both, so the link
/// builder and URI reader refuse the mixed qualifier sequences.
#[test]
fn refuses_a_link_mixing_qualifier_sequences() {
    let cases = [(
        format!("01{GTIN}10BATCH01\u{1D}235T1"),
        "https://id.example.com/01/09506000134352/10/BATCH01/235/T1",
        "10",
    )];
    for (element_string, uri, expected_first) in cases {
        let parsed = ElementString::parse(&element_string).expect("parses");
        let from_element = parsed
            .to_digital_link("https://id.example.com")
            .expect_err("mixes qualifier sequences");
        let from_uri = DigitalLink::parse(uri).expect_err("mixes qualifier sequences");

        assert!(
            matches!(
                &from_element,
                DigitalLinkError::MixedQualifierSequences { primary_key, first, second }
                    if primary_key == "01" && first == expected_first && second == "235"
            ),
            "got {from_element:?}"
        );
        assert_eq!(from_element.to_string(), from_uri.to_string());
    }
}

/// GS1 defines sixteen Digital Link primary keys and this crate builds
/// links only on GTIN. An element string keyed on another one still
/// *decodes* — the data is not lost — but cannot become a link yet.
#[test]
fn decodes_a_non_gtin_primary_key_but_cannot_build_a_link() {
    // AI 8003 (GRAI): a leading zero, a 13-digit key, then an optional
    // serial — variable length overall, so the value runs to the end.
    //
    // Note the input must not be written as `8003` + `0` + the key by
    // accident: `8030` is itself an assigned AI, and the prefix rule would
    // correctly read that instead. The AI here is the first four characters.
    let parsed = ElementString::parse("800309506000134352ASSET1").expect("decodes");
    assert_eq!(
        parsed.other,
        vec![("8003".to_owned(), "09506000134352ASSET1".to_owned())]
    );

    let err = parsed
        .to_digital_link("https://id.example.com")
        .expect_err("no GTIN present");
    assert!(matches!(err, DigitalLinkError::MissingGtin), "got {err:?}");
}

/// An element string with no AI 01 has no GTIN to build a link on, and names
/// that as `MissingGtin`. It is not a URI, so the path-level
/// `MissingPrimaryKey` does not apply.
#[test]
fn an_element_string_without_ai_01_still_names_the_missing_gtin() {
    let parsed = ElementString::parse(&format!("00{}", "0".repeat(18))).expect("AI 00 is valid");
    assert!(parsed.gtin.is_none());

    let err = parsed
        .to_digital_link("https://id.example.com")
        .expect_err("no GTIN present");
    assert!(matches!(err, DigitalLinkError::MissingGtin), "got {err:?}");
}

/// AI 8030 is a digital signature in CSET 64: letters of both cases, digits, `-`, `_`, `=`.
#[test]
fn a_digital_signature_draws_from_the_sixty_four_character_set() {
    let read = |signature: &str| ElementString::parse(&format!("01{GTIN}21A\u{1D}8030{signature}"));
    assert!(read("Az09-_=").is_ok(), "{:?}", read("Az09-_="));
    for outside in ["Az+", "Az/", "Az."] {
        assert!(read(outside).is_err(), "{outside}");
    }
}
