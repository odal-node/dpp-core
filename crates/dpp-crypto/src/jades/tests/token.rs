//! The shape check on the token a time-stamping port returns.

use super::super::timestamp::is_time_stamp_token;

/// The `id-signedData` content type, with its tag and length.
const SIGNED_DATA: [u8; 11] = [
    0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
];

/// `ContentInfo { id-signedData, [0] { SEQUENCE {} } }`: the smallest value the check
/// accepts.
const MINIMAL: [u8; 17] = [
    0x30, 0x0f, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02, 0xa0, 0x02, 0x30,
    0x00,
];

#[test]
fn accepts_a_content_info_of_type_signed_data_with_its_content() {
    assert!(is_time_stamp_token(&MINIMAL));
}

#[test]
fn accepts_long_form_and_indefinite_lengths() {
    let mut long_form = vec![0x30, 0x81, 0x0f];
    long_form.extend_from_slice(&MINIMAL[2..]);
    assert!(is_time_stamp_token(&long_form));

    let mut two_octets = vec![0x30, 0x82, 0x00, 0x0f];
    two_octets.extend_from_slice(&MINIMAL[2..]);
    assert!(is_time_stamp_token(&two_octets));

    // BER, as some time-stamping services write it: indefinite outer length, and again
    // for the `[0]` that holds the SignedData, each with its end-of-contents octets.
    let mut indefinite = vec![0x30, 0x80];
    indefinite.extend_from_slice(&MINIMAL[2..]);
    indefinite.extend_from_slice(&[0x00, 0x00]);
    assert!(is_time_stamp_token(&indefinite));

    let mut nested = vec![0x30, 0x80];
    nested.extend_from_slice(&SIGNED_DATA);
    nested.extend_from_slice(&[0xa0, 0x80, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert!(is_time_stamp_token(&nested));
}

#[test]
fn refuses_what_is_not_a_time_stamp_token() {
    // An empty buffer, a lone tag, and a tag with no length.
    assert!(!is_time_stamp_token(&[]));
    assert!(!is_time_stamp_token(&[0x30]));
    assert!(!is_time_stamp_token(&[0x30, 0x80]));

    // A `TimeStampResp`: a SEQUENCE that opens with a PKIStatusInfo SEQUENCE.
    assert!(!is_time_stamp_token(&[
        0x30, 0x05, 0x30, 0x03, 0x02, 0x01, 0x00
    ]));

    // The right content type under the wrong outer tag, or another content type.
    let mut wrong_tag = MINIMAL;
    wrong_tag[0] = 0x31;
    assert!(!is_time_stamp_token(&wrong_tag));
    let mut wrong_oid = MINIMAL;
    wrong_oid[12] = 0x01;
    assert!(!is_time_stamp_token(&wrong_oid));

    // A length that does not account for the bytes that follow: truncated, or
    // trailing bytes after the SEQUENCE.
    assert!(!is_time_stamp_token(&MINIMAL[..16]));
    let mut trailing = MINIMAL.to_vec();
    trailing.push(0x00);
    assert!(!is_time_stamp_token(&trailing));

    // Text that was meant to be binary.
    assert!(!is_time_stamp_token(b"MIIC...base64 of a token..."));
    assert!(!is_time_stamp_token(b"-----BEGIN TIMESTAMP-----"));
}

#[test]
fn refuses_a_content_type_with_no_signed_data_after_it() {
    // Nothing after the content type, which is all an earlier version of the check read.
    let mut only_the_type = vec![0x30, 0x0b];
    only_the_type.extend_from_slice(&SIGNED_DATA);
    assert!(!is_time_stamp_token(&only_the_type));

    // An indefinite length that stops after the content type, or never closes.
    let mut truncated = vec![0x30, 0x80];
    truncated.extend_from_slice(&SIGNED_DATA);
    assert!(!is_time_stamp_token(&truncated));
    truncated.extend_from_slice(&[0xa0, 0x02, 0x30, 0x00]);
    assert!(
        !is_time_stamp_token(&truncated),
        "no end-of-contents octets"
    );

    // `[0]` that does not hold a SEQUENCE, is empty, or is not the last element.
    for after_type in [
        &[0xa0, 0x02, 0x02, 0x00][..],
        &[0xa0, 0x00][..],
        &[0xa1, 0x02, 0x30, 0x00][..],
        &[0xa0, 0x03, 0x30, 0x00][..],
        &[0xa0, 0x02, 0x30, 0x00, 0x05, 0x00][..],
    ] {
        let mut token = vec![
            0x30,
            u8::try_from(SIGNED_DATA.len() + after_type.len()).expect("short"),
        ];
        token.extend_from_slice(&SIGNED_DATA);
        token.extend_from_slice(after_type);
        assert!(!is_time_stamp_token(&token), "{after_type:02x?}");
    }
}

#[test]
fn refuses_a_length_wider_than_the_buffer_can_hold() {
    // Five length octets, and eight: neither is a length a token can have.
    assert!(!is_time_stamp_token(&[
        0x30, 0x85, 0x00, 0x00, 0x00, 0x00, 0x0f, 0x06
    ]));
    assert!(!is_time_stamp_token(&[
        0x30, 0x88, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff
    ]));
    // Declared long form, but fewer length octets than declared.
    assert!(!is_time_stamp_token(&[0x30, 0x82, 0x0f]));
}

/// A real token is longer than one length octet can say, so its length is read across two
/// or more, the most significant first. Four is as many as a length may take.
#[test]
fn accepts_a_token_longer_than_one_length_octet_can_say() {
    let content = 300_u16.to_be_bytes();
    let mut signed_data = vec![0x30, 0x82, content[0], content[1]];
    signed_data.extend(std::iter::repeat_n(0x05, 300));
    let explicit = u16::try_from(signed_data.len())
        .expect("short")
        .to_be_bytes();
    let mut body = SIGNED_DATA.to_vec();
    body.extend([0xa0, 0x82, explicit[0], explicit[1]]);
    body.extend(&signed_data);

    let whole = u16::try_from(body.len()).expect("short").to_be_bytes();
    for length in [
        vec![0x82, whole[0], whole[1]],
        vec![0x84, 0x00, 0x00, whole[0], whole[1]],
    ] {
        let mut token = vec![0x30];
        token.extend(&length);
        token.extend(&body);
        assert!(is_time_stamp_token(&token), "{length:02x?}");
        token.pop();
        assert!(
            !is_time_stamp_token(&token),
            "{length:02x?}, one octet short"
        );
    }
}
