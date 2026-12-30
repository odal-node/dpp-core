//! What [`check_integrity`] accepts: one Subresource Integrity hash in the standard padded
//! base64 alphabet, of exactly the length its algorithm gives, and nothing a reader would
//! have to interpret.

use super::super::integrity::*;
use alloc::format;
use alloc::string::String;

/// A digest of `data_len` base64 characters followed by `padding` equals signs.
fn digest(data_len: usize, padding: usize) -> String {
    let mut out = String::new();
    for i in 0..data_len {
        out.push(
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"[i % 64] as char,
        );
    }
    for _ in 0..padding {
        out.push('=');
    }
    out
}

fn sha256() -> String {
    format!("sha256-{}", digest(43, 1))
}

fn sha384() -> String {
    format!("sha384-{}", digest(64, 0))
}

fn sha512() -> String {
    format!("sha512-{}", digest(86, 2))
}

#[test]
fn a_digest_of_each_algorithms_length_is_accepted() {
    for value in [sha256(), sha384(), sha512()] {
        assert_eq!(check_integrity(&value), Ok(()), "{value}");
        assert!(is_integrity(&value), "{value}");
    }
    // The two characters outside the letters and digits are part of the alphabet.
    let plus_slash = format!("sha256-{}+/=", "A".repeat(41));
    assert_eq!(check_integrity(&plus_slash), Ok(()));
}

#[test]
fn an_algorithm_that_is_not_offered_is_refused() {
    for value in [
        "",
        "-",
        "sha256",
        "sha1-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        "md5-AAAAAAAAAAAAAAAAAAAAAA==",
        "sha-256-AAAA",
        "SHA256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        "Sha384-AAAA",
        " sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        "sha3-256-AAAA",
        "sha256 AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
    ] {
        assert_eq!(
            check_integrity(value),
            Err(IntegrityRejection::Algorithm),
            "{value:?}"
        );
    }
}

#[test]
fn a_digest_of_the_wrong_length_is_refused() {
    for value in [
        format!("sha256-{}", digest(42, 1)),
        format!("sha256-{}", digest(44, 1)),
        format!("sha256-{}", digest(44, 0)),
        format!("sha256-{}", digest(43, 0)),
        format!("sha256-{}", digest(42, 2)),
        format!("sha384-{}", digest(63, 0)),
        format!("sha384-{}", digest(65, 0)),
        format!("sha384-{}", digest(63, 1)),
        format!("sha512-{}", digest(86, 1)),
        format!("sha512-{}", digest(87, 1)),
        format!("sha512-{}", digest(86, 0)),
        format!("sha512-{}", digest(85, 3)),
        // A digest of another algorithm's length.
        format!("sha256-{}", digest(64, 0)),
        format!("sha384-{}", digest(43, 1)),
        format!("sha512-{}", digest(64, 0)),
        String::from("sha256-"),
    ] {
        assert_eq!(
            check_integrity(&value),
            Err(IntegrityRejection::Digest),
            "{value:?}"
        );
    }
}

#[test]
fn only_the_standard_alphabet_and_only_the_last_characters_may_pad() {
    for value in [
        // The URL-safe alphabet.
        format!("sha256-{}-_=", "A".repeat(41)),
        format!("sha384-{}-", "A".repeat(63)),
        format!("sha384-{}_", "A".repeat(63)),
        // A padding character inside the digest, and a character that is not base64.
        format!("sha256-{}=A=", "A".repeat(41)),
        format!("sha256-{}*=", "A".repeat(41)),
        format!("sha384-{}.", "A".repeat(63)),
        format!("sha384-{}é", "A".repeat(62)),
        // Whitespace, a list of hashes, an option and a trailing newline.
        format!("{} ", sha256()),
        format!("{}\n", sha256()),
        format!("{} {}", sha256(), sha384()),
        format!("{}?ct=application/pdf", sha384()),
        format!("{} ?x", sha512()),
    ] {
        assert_eq!(
            check_integrity(&value),
            Err(IntegrityRejection::Digest),
            "{value:?}"
        );
    }
}

#[test]
fn the_yes_or_no_form_agrees_with_the_check() {
    assert!(is_integrity(&sha256()));
    assert!(!is_integrity("sha1-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="));
    assert!(!is_integrity(""));
}
