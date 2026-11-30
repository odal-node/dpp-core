//! The shape check on the token a time-stamping port returns.

use super::super::timestamp::is_time_stamp_token;

/// `ContentInfo { id-signedData }`: the smallest value the check accepts.
const MINIMAL: [u8; 13] = [
    0x30, 0x0b, 0x06, 0x09, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02,
];

#[test]
fn accepts_a_content_info_of_type_signed_data() {
    assert!(is_time_stamp_token(&MINIMAL));
}

#[test]
fn accepts_long_form_and_indefinite_lengths() {
    let mut long_form = vec![0x30, 0x81, 0x0b];
    long_form.extend_from_slice(&MINIMAL[2..]);
    assert!(is_time_stamp_token(&long_form));

    let mut two_octets = vec![0x30, 0x82, 0x00, 0x0b];
    two_octets.extend_from_slice(&MINIMAL[2..]);
    assert!(is_time_stamp_token(&two_octets));

    let mut indefinite = vec![0x30, 0x80];
    indefinite.extend_from_slice(&MINIMAL[2..]);
    indefinite.extend_from_slice(&[0x00, 0x00]);
    assert!(is_time_stamp_token(&indefinite));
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
    assert!(!is_time_stamp_token(&MINIMAL[..12]));
    let mut trailing = MINIMAL.to_vec();
    trailing.push(0x00);
    assert!(!is_time_stamp_token(&trailing));

    // Text that was meant to be binary.
    assert!(!is_time_stamp_token(b"MIIC...base64 of a token..."));
    assert!(!is_time_stamp_token(b"-----BEGIN TIMESTAMP-----"));
}

#[test]
fn refuses_a_length_wider_than_the_buffer_can_hold() {
    // Five length octets, and eight: neither is a length a token can have.
    assert!(!is_time_stamp_token(&[
        0x30, 0x85, 0x00, 0x00, 0x00, 0x00, 0x0b, 0x06
    ]));
    assert!(!is_time_stamp_token(&[
        0x30, 0x88, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff
    ]));
    // Declared long form, but fewer length octets than declared.
    assert!(!is_time_stamp_token(&[0x30, 0x82, 0x0b]));
}
