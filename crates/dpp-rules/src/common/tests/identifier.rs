//! What [`is_absolute_web_url`], [`is_absolute_web_locator`] and
//! [`check_did`] accept, and the values the
//! plugin tier used to let through before both tiers shared them.

use super::super::identifier::*;
use alloc::format;

#[test]
fn an_absolute_web_url_needs_a_host() {
    assert!(is_absolute_web_url("https://example.com/01/09506000134352"));
    assert!(is_absolute_web_url("http://example.com"));
    // The two the prefix-and-remainder test let through.
    assert!(!is_absolute_web_url("https:///p/1"));
    assert!(!is_absolute_web_url("https://?q"));
    assert!(!is_absolute_web_url("https://"));
    assert!(!is_absolute_web_url("https://exa mple.com"));
    assert!(!is_absolute_web_url("ftp://example.com"));
    assert!(!is_absolute_web_url("example.com"));
}

/// 🚨 A host is what is left of the authority after the user information and
/// before the port. `https://@/x` has a non-empty authority and no host.
#[test]
fn a_host_empty_after_user_information_or_before_a_port_is_refused() {
    for bad in [
        "https://@/x",
        "https://user@/x",
        "https://@:443/x",
        "https://user:pw@:8443/x",
        "https://:443/x",
    ] {
        assert_eq!(
            check_web_url(bad),
            Err(WebUrlRejection::NotAnAbsoluteWebUrl),
            "{bad:?}"
        );
    }
}

#[test]
fn user_information_and_a_port_around_a_host_are_accepted() {
    for good in [
        "https://user@example.com/x",
        "https://example.com:8443/x",
        "https://[::1]:8443/x",
        "http://example.com",
    ] {
        assert_eq!(check_web_url(good), Ok(()), "{good:?}");
    }
}

/// 🚨 A link is printable ASCII, and it is refused rather than rewritten.
///
/// EN 18219:2026 clause 4.3.2 makes a unique identifier an ISO/IEC 646 string, and
/// as a URI it is percent-encoded. These two used to pass: both are a non-empty
/// authority and no whitespace, and nothing looked at what the characters were.
#[test]
fn a_link_with_a_raw_non_ascii_character_is_refused_not_converted() {
    // The two the issue names.
    assert_eq!(
        check_web_url("https://exämple.com/item"),
        Err(WebUrlRejection::NonAsciiHost('ä'))
    );
    assert_eq!(
        check_web_url("https://example.com/ü"),
        Err(WebUrlRejection::NotPrintableAscii('ü'))
    );

    // The same links, written the way the standard asks, are accepted: the path
    // percent-encoded, the host in punycode.
    assert_eq!(check_web_url("https://example.com/%C3%BC"), Ok(()));
    assert_eq!(check_web_url("https://xn--exmple-cua.com/item"), Ok(()));
    assert_eq!(
        check_web_url("https://xn--exmple-cua.com/%C3%BC?q=%C3%A4#%C3%B6"),
        Ok(())
    );

    // Whatever the script: the check is on ASCII, not on one alphabet.
    assert_eq!(
        check_web_url("https://例え.jp/"),
        Err(WebUrlRejection::NonAsciiHost('例'))
    );
    assert_eq!(
        check_web_url("https://example.com/商品/1"),
        Err(WebUrlRejection::NotPrintableAscii('商'))
    );
}

#[test]
fn a_non_ascii_character_is_judged_by_where_it_sits() {
    // The host is what follows the last `@` of the authority. User information
    // before it is percent-encoded, not punycoded, so it gets the other remedy.
    assert_eq!(
        check_web_url("https://üser@example.com/"),
        Err(WebUrlRejection::NotPrintableAscii('ü'))
    );
    assert_eq!(
        check_web_url("https://user@exämple.com/"),
        Err(WebUrlRejection::NonAsciiHost('ä'))
    );
    // An `@` after the authority ends belongs to the path, and moves nothing.
    assert_eq!(
        check_web_url("https://example.com/a@ü"),
        Err(WebUrlRejection::NotPrintableAscii('ü'))
    );
    // The query and the fragment are not the host either.
    assert_eq!(
        check_web_url("https://example.com/?q=é"),
        Err(WebUrlRejection::NotPrintableAscii('é'))
    );
    assert_eq!(
        check_web_url("https://example.com/#é"),
        Err(WebUrlRejection::NotPrintableAscii('é'))
    );
    // The first offender is the one named, wherever the others are.
    assert_eq!(
        check_web_url("https://example.com/ü/é"),
        Err(WebUrlRejection::NotPrintableAscii('ü'))
    );
    assert_eq!(
        check_web_url("https://exämple.com/ü"),
        Err(WebUrlRejection::NonAsciiHost('ä'))
    );
}

#[test]
fn a_control_character_is_outside_printable_ascii_too() {
    assert_eq!(
        check_web_url("https://example.com/\u{1}"),
        Err(WebUrlRejection::NotPrintableAscii('\u{1}'))
    );
    assert_eq!(
        check_web_url("https://example.com/\u{7f}"),
        Err(WebUrlRejection::NotPrintableAscii('\u{7f}'))
    );
    // Vertical tab is a control character, not one of the ASCII whitespace.
    assert_eq!(
        check_web_url("https://example.com/\u{b}"),
        Err(WebUrlRejection::NotPrintableAscii('\u{b}'))
    );
    // An ASCII control character in the host is not a Unicode host.
    assert_eq!(
        check_web_url("https://exa\u{1}mple.com/"),
        Err(WebUrlRejection::NotPrintableAscii('\u{1}'))
    );
}

#[test]
fn whitespace_and_a_missing_host_are_decided_before_any_character() {
    // ASCII whitespace keeps the verdict it always had.
    for bad in [
        "https://exa mple.com",
        "https://example.com/a b",
        "https://example.com/\t",
        "https://example.com/\n",
    ] {
        assert_eq!(
            check_web_url(bad),
            Err(WebUrlRejection::NotAnAbsoluteWebUrl),
            "{bad:?}"
        );
    }
    // No host to resolve, so there is nothing to say about its characters.
    assert_eq!(
        check_web_url("https:///ü"),
        Err(WebUrlRejection::NotAnAbsoluteWebUrl)
    );
    assert_eq!(
        check_web_url("ü://example.com"),
        Err(WebUrlRejection::NotAnAbsoluteWebUrl)
    );
    // Non-ASCII whitespace is a non-ASCII character first, and gets that remedy.
    assert_eq!(
        check_web_url("https://exa\u{a0}mple.com"),
        Err(WebUrlRejection::NonAsciiHost('\u{a0}'))
    );
}

#[test]
fn the_boolean_form_agrees_with_the_check() {
    for url in [
        "https://example.com/01/09506000134352",
        "https://example.com/%C3%BC",
        "https://example.com/ü",
        "https://exämple.com/",
        "https://exa mple.com",
        "https://",
        "example.com",
    ] {
        assert_eq!(
            is_absolute_web_url(url),
            check_web_url(url).is_ok(),
            "{url}"
        );
    }
    assert!(!is_absolute_web_url("https://exämple.com/item"));
    assert!(!is_absolute_web_url("https://example.com/ü"));
}

/// RFC 3986 section 3.1: a scheme is read in any letter case. A locator is
/// followed and never compared, so it takes all of them.
#[test]
fn a_web_locator_takes_its_scheme_in_any_letter_case() {
    for url in [
        "https://example.com",
        "HTTPS://example.com",
        "Http://example.com/x",
        "hTtPs://example.com:8443/x",
        "HTTP://user@example.com/x?q#f",
    ] {
        assert_eq!(check_web_locator(url), Ok(()), "{url}");
        assert!(is_absolute_web_locator(url), "{url}");
    }
}

/// An identifier is compared as a string, so the canonical lower-case scheme is
/// the only one it keeps: a spelling nothing else would write never matches.
#[test]
fn a_web_url_identifier_still_refuses_an_upper_case_scheme() {
    for url in [
        "HTTPS://example.com",
        "Http://example.com/x",
        "hTtPs://a.example",
    ] {
        assert_eq!(
            check_web_url(url),
            Err(WebUrlRejection::NotAnAbsoluteWebUrl),
            "{url}"
        );
        assert!(!is_absolute_web_url(url), "{url}");
    }
}

/// Past the scheme the locator is the identifier check, so what the one refuses
/// the other refuses, and names the same character.
#[test]
fn a_web_locator_refuses_what_a_web_url_refuses() {
    for rest in [
        "@/x",
        ":443/x",
        "",
        "/p/1",
        "?q",
        "exa mple.com",
        "example.com/a b",
        "exämple.com/",
        "example.com/ü",
        "example.com/\u{7}",
        "\u{a0}example.com",
    ] {
        for scheme in ["https://", "http://", "HTTPS://", "Http://"] {
            let locator = format!("{scheme}{rest}");
            let lower = format!("{}{rest}", scheme.to_ascii_lowercase());
            assert_eq!(
                check_web_locator(&locator),
                check_web_url(&lower),
                "{locator:?}"
            );
            assert!(check_web_locator(&locator).is_err(), "{locator:?}");
        }
    }
    for url in [
        "ftp://x",
        "ftp://example.com",
        "FTP://example.com",
        "example.com",
        "HTTPS:/example.com",
        "HTTPS//example.com",
        "httpss://example.com",
        "",
        "ht",
        "HTTPS",
        "mailto:info@example.com",
        "ünicode://example.com",
        "https:/\u{fc}/x",
    ] {
        assert_eq!(
            check_web_locator(url),
            Err(WebUrlRejection::NotAnAbsoluteWebUrl),
            "{url:?}"
        );
        assert!(!is_absolute_web_locator(url), "{url:?}");
    }
}

#[test]
fn a_web_locator_agrees_with_a_web_url_on_every_lower_case_link() {
    for url in [
        "https://example.com/01/09506000134352",
        "http://example.com",
        "https://example.com/ü",
        "https://exämple.com/",
        "https://exa mple.com",
        "https://@/x",
        "https://",
        "ftp://example.com",
        "example.com",
    ] {
        assert_eq!(check_web_locator(url), check_web_url(url), "{url}");
    }
}

#[test]
fn a_did_needs_a_named_method_and_a_well_formed_id() {
    assert_eq!(check_did("did:web:example.com"), Ok(()));
    assert_eq!(check_did("did:ethr:0xAbC123"), Ok(()));
    assert_eq!(check_did("did:ebsi:z25a23eWUxQQzmAgnD9srpuU"), Ok(()));
    // A colon-separated id: only the last segment must be non-empty.
    assert_eq!(check_did("did:web:example.com:products:1"), Ok(()));
    assert_eq!(check_did("did:web:ex%2Fample"), Ok(()));

    // The one the non-empty-remainder test let through.
    assert_eq!(check_did("did:web: "), Err(DidRejection::Malformed));
    assert_eq!(check_did("did:web:"), Err(DidRejection::EmptyMethodId));
    assert_eq!(
        check_did("did:key:z6Mk"),
        Err(DidRejection::UnsupportedMethod("key"))
    );
    assert_eq!(check_did("did:web:a:"), Err(DidRejection::Malformed));
    // `%2a` would be a *valid* escape — `a` is a hex digit. The truncated
    // one that is not is `%2z`.
    assert_eq!(
        check_did("did:web:ex%2zample"),
        Err(DidRejection::Malformed)
    );
    assert_eq!(
        check_did("did:web:trailing%2"),
        Err(DidRejection::Malformed)
    );
    assert_eq!(check_did("did:web"), Err(DidRejection::Malformed));
    assert_eq!(check_did("web:example.com"), Err(DidRejection::Malformed));
}

#[test]
fn an_lei_is_twenty_upper_case_characters_with_a_correct_iso_7064_check() {
    // The two characters at the end are the check digits, and these two carry
    // correct ones.
    assert!(is_valid_lei("529900T8BM49AURSDO55"));
    assert!(is_valid_lei("5493001KJTIIGC8Y1R12"));

    // One digit moved, so the check fails.
    assert!(!is_valid_lei("529900T8BM49AURSDO56"));
    assert!(!is_valid_lei("5493001KJTIIGC8Y1R13"));
    // Not folded: the identifier that is stored has to be the one that is printed.
    assert!(!is_valid_lei("529900t8bm49aursdo55"));
    // Twenty characters, and ASCII ones.
    assert!(!is_valid_lei("529900T8BM49AURSDO5"));
    assert!(!is_valid_lei("529900T8BM49AURSDO555"));
    // Leading zeros leave the check digits correct and make it another string.
    assert!(!is_valid_lei("00529900T8BM49AURSDO55"));
    assert!(!is_valid_lei(""));
    assert!(!is_valid_lei("529900T8BM49AURSDÖ55"));
}

#[test]
fn a_duns_number_is_nine_ascii_digits() {
    assert!(is_duns("123456789"));
    assert!(is_duns("000000000"));
    for bad in [
        "",
        "12345678",
        "1234567890",
        "12345678a",
        "12345 789",
        "１２３４５６７８９",
    ] {
        assert!(!is_duns(bad), "{bad:?}");
    }
}

#[test]
fn an_ai_21_serial_is_one_to_twenty_cset_82_characters() {
    assert_eq!(check_gs1_serial("SN-2026/00042"), Ok(()));
    assert_eq!(check_gs1_serial("cdef1032547698badcfe"), Ok(()));
    assert_eq!(check_gs1_serial("!\"%&'()*+,-./:;<=>?_"), Ok(()));

    assert_eq!(check_gs1_serial(""), Err(Gs1ValueRejection::Empty));
    assert_eq!(
        check_gs1_serial("123456789012345678901"),
        Err(Gs1ValueRejection::TooLong { chars: 21 })
    );
    // Counted in characters, not bytes: a two-byte character is one too many
    // for the character set, not two too many for the length.
    assert_eq!(
        check_gs1_serial("é"),
        Err(Gs1ValueRejection::OutsideCset82('é'))
    );
    for outside in [
        ' ', '#', '$', '@', '[', '\\', ']', '^', '`', '{', '|', '}', '~',
    ] {
        assert_eq!(
            check_gs1_serial(&format!("SN{outside}1")),
            Err(Gs1ValueRejection::OutsideCset82(outside)),
            "{outside:?} is not in CSET 82"
        );
    }
}

/// AI 10 is `X..20` like AI 21, so a lot is held to the same bounds and the
/// same character set — which is what a batch-level carrier prints.
#[test]
fn an_ai_10_lot_is_one_to_twenty_cset_82_characters() {
    assert_eq!(check_gs1_lot("LOT-2026/A"), Ok(()));
    assert_eq!(check_gs1_lot("12345678901234567890"), Ok(()));

    assert_eq!(check_gs1_lot(""), Err(Gs1ValueRejection::Empty));
    assert_eq!(
        check_gs1_lot("123456789012345678901"),
        Err(Gs1ValueRejection::TooLong { chars: 21 })
    );
    assert_eq!(
        check_gs1_lot("LOT A"),
        Err(Gs1ValueRejection::OutsideCset82(' '))
    );
}

/// The table has eighty-two members, as its name says. A count is weak
/// evidence of the *right* members — the GS1 oracle is what checks those —
/// but it catches a character dropped or duplicated in editing.
#[test]
fn cset_82_has_eighty_two_members() {
    let members = (0u8..=127).filter(|b| is_cset_82(char::from(*b))).count();
    assert_eq!(members, 82);
}

/// The GS1 check digit, against a GTIN-14 and a GLN whose check digits are known.
#[test]
fn the_gs1_check_digit_matches_known_keys() {
    assert_eq!(gs1_check_digit(&[0, 9, 5, 0, 6, 0, 0, 0, 1, 3, 4, 3, 5]), 2);
    assert_eq!(gs1_check_digit(&[4, 0, 1, 2, 3, 4, 5, 0, 0, 0, 0, 0]), 9);
    assert_eq!(check_gs1_key("09506000134352", 14), Ok(()));
    assert_eq!(check_gs1_key("4012345000009", 13), Ok(()));
}

/// A wrong check digit names both digits, and of the ten digits a key can end in,
/// only the one its data calls for is accepted.
#[test]
fn a_gs1_key_with_the_wrong_check_digit_names_both_digits() {
    assert_eq!(
        check_gs1_key("09506000134353", 14),
        Err(Gs1KeyRejection::InvalidCheckDigit {
            expected: 2,
            actual: 3
        })
    );
    let accepted: alloc::vec::Vec<u8> = (0..=9u8)
        .filter(|d| check_gs1_key(&format!("0950600013435{d}"), 14).is_ok())
        .collect();
    assert_eq!(accepted, [2]);
}

/// A wrong length, a character that is not an ASCII digit, and a length with no
/// digit to check are all the format, and none of them is a panic.
#[test]
fn a_gs1_key_of_the_wrong_shape_is_a_format_refusal() {
    for (value, len) in [
        ("0950600013435", 14),
        ("095060001343520", 14),
        ("0950600013435A", 14),
        ("09506000134 52", 14),
        ("0950600013435\u{0662}", 14),
        ("", 14),
        ("", 0),
        ("5", 0),
    ] {
        assert_eq!(
            check_gs1_key(value, len),
            Err(Gs1KeyRejection::InvalidFormat),
            "{value:?} at length {len}"
        );
    }
}

/// The length is the caller's: an SSCC's eighteen digits are checked like a
/// GTIN's fourteen.
#[test]
fn a_gs1_key_longer_than_a_gtin_is_checked() {
    let data = [0, 0, 9, 5, 0, 6, 0, 0, 0, 1, 3, 4, 0, 0, 0, 0, 1];
    let check = gs1_check_digit(&data);
    let sscc: alloc::string::String = data
        .iter()
        .chain([check].iter())
        .map(|d| char::from(b'0' + d))
        .collect();
    assert_eq!(check_gs1_key(&sscc, 18), Ok(()));
}
