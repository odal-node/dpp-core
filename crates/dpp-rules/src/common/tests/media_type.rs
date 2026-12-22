//! What [`check_media_type`] accepts: a bare `type/subtype` of RFC 6838 section 4.2
//! restricted names, and nothing a reader would have to interpret.

use super::super::media_type::*;
use alloc::format;

#[test]
fn the_media_types_a_document_is_stored_under_are_accepted() {
    for media_type in [
        "application/pdf",
        "text/html",
        "image/svg+xml",
        "application/vnd.ms-excel",
        "application/ld+json",
        "application/x-vendor_thing",
        "APPLICATION/PDF",
        "a/b",
        "1/2",
        "application/vnd.example.v2+json",
        "text/vnd.a!#$&-^_.+b",
    ] {
        assert_eq!(check_media_type(media_type), Ok(()), "{media_type}");
        assert!(is_media_type(media_type), "{media_type}");
    }
}

#[test]
fn a_value_with_no_slash_has_no_subtype() {
    for value in [
        "",
        "pdf",
        "application",
        "application.pdf",
        "application\\pdf",
    ] {
        assert_eq!(
            check_media_type(value),
            Err(MediaTypeRejection::NoSlash),
            "{value:?}"
        );
    }
}

#[test]
fn the_type_is_a_restricted_name() {
    for value in [
        "/pdf",
        " application/pdf",
        "application /pdf",
        "-application/pdf",
        ".x/pdf",
        "+x/pdf",
        "app lication/pdf",
        "applicatiön/pdf",
        "application*/pdf",
        "a;b/pdf",
    ] {
        assert_eq!(
            check_media_type(value),
            Err(MediaTypeRejection::InvalidType),
            "{value:?}"
        );
    }
}

#[test]
fn the_subtype_is_a_restricted_name() {
    for value in [
        "application/",
        "application/ pdf",
        "application/pdf ",
        "application/pdf\n",
        "application/-pdf",
        "application/.pdf",
        "application/pdf/x",
        "application/pdf; charset=utf-8",
        "application/pdf;q=1",
        "application/p df",
        "application/pdf,text/html",
        "application/pdf*",
        "application/pdfé",
    ] {
        assert_eq!(
            check_media_type(value),
            Err(MediaTypeRejection::InvalidSubtype),
            "{value:?}"
        );
        assert!(!is_media_type(value), "{value:?}");
    }
}

/// RFC 6838 section 4.2: a first character and up to 126 more, so 127 in all.
#[test]
fn a_name_is_at_most_127_characters() {
    let name = |len: usize| "a".repeat(len);
    assert_eq!(check_media_type(&format!("{}/pdf", name(127))), Ok(()));
    assert_eq!(
        check_media_type(&format!("application/{}", name(127))),
        Ok(())
    );
    assert_eq!(
        check_media_type(&format!("{}/pdf", name(128))),
        Err(MediaTypeRejection::InvalidType)
    );
    assert_eq!(
        check_media_type(&format!("application/{}", name(128))),
        Err(MediaTypeRejection::InvalidSubtype)
    );
}
