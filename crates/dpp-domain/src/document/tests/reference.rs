//! What a [`DocumentReference`] accepts on the way in and on the way back, and what
//! it writes.

use dpp_rules::common::identifier::WebUrlRejection;
use dpp_rules::common::media_type::MediaTypeRejection;
use serde_json::json;

use super::super::{DocumentReference, DocumentReferenceError};

fn reference() -> DocumentReference {
    DocumentReference::new(
        "https://example.com/docs/declaration.pdf",
        "application/pdf",
        Some("Declaration of conformity".to_owned()),
    )
    .expect("a reference")
}

#[test]
fn a_reference_reads_back_what_it_was_given() {
    let reference = reference();
    assert_eq!(reference.url(), "https://example.com/docs/declaration.pdf");
    assert_eq!(reference.media_type(), "application/pdf");
    assert_eq!(reference.title(), Some("Declaration of conformity"));
}

#[test]
fn it_writes_the_three_wire_keys_and_leaves_an_absent_title_out() {
    assert_eq!(
        serde_json::to_value(reference()).expect("serialises"),
        json!({
            "url": "https://example.com/docs/declaration.pdf",
            "mediaType": "application/pdf",
            "title": "Declaration of conformity"
        })
    );
    let untitled =
        DocumentReference::new("https://example.com/a", "text/html", None).expect("a reference");
    assert_eq!(
        serde_json::to_value(untitled).expect("serialises"),
        json!({ "url": "https://example.com/a", "mediaType": "text/html" })
    );
}

/// A locator is followed and never compared, so the scheme takes any letter case
/// and the link is stored as written.
#[test]
fn the_url_is_a_locator_stored_as_written() {
    let reference = DocumentReference::new("HTTPS://Example.com/Doc.PDF", "application/pdf", None)
        .expect("a locator");
    assert_eq!(reference.url(), "HTTPS://Example.com/Doc.PDF");
}

#[test]
fn a_url_that_is_not_an_absolute_web_locator_is_refused() {
    for url in [
        "",
        "example.com/doc.pdf",
        "ftp://example.com/doc.pdf",
        "https:///doc.pdf",
        "https://example.com/a b",
        "https://example.com/ü",
        "mailto:info@example.com",
    ] {
        assert!(
            matches!(
                DocumentReference::new(url, "application/pdf", None),
                Err(DocumentReferenceError::Url { .. })
            ),
            "{url:?}"
        );
    }
    assert_eq!(
        DocumentReference::new("ftp://example.com/x", "application/pdf", None),
        Err(DocumentReferenceError::Url {
            url: "ftp://example.com/x".to_owned(),
            reason: WebUrlRejection::NotAnAbsoluteWebUrl,
        })
    );
}

/// The media type is stored, never guessed: a link ending in `.pdf` does not make
/// a missing or malformed media type acceptable.
#[test]
fn a_media_type_that_is_not_a_type_and_subtype_is_refused() {
    for media_type in [
        "",
        "pdf",
        ".pdf",
        "application",
        "application/",
        "/pdf",
        "application/pdf; charset=utf-8",
        "application/pdf/x",
        " application/pdf",
    ] {
        assert!(
            matches!(
                DocumentReference::new("https://example.com/doc.pdf", media_type, None),
                Err(DocumentReferenceError::MediaType { .. })
            ),
            "{media_type:?}"
        );
    }
    assert_eq!(
        DocumentReference::new("https://example.com/doc.pdf", "pdf", None),
        Err(DocumentReferenceError::MediaType {
            media_type: "pdf".to_owned(),
            reason: MediaTypeRejection::NoSlash,
        })
    );
}

#[test]
fn a_blank_title_is_refused_and_an_absent_one_is_not() {
    for title in ["", "  ", "\t\n"] {
        assert_eq!(
            DocumentReference::new(
                "https://example.com/doc.pdf",
                "application/pdf",
                Some(title.to_owned())
            ),
            Err(DocumentReferenceError::BlankTitle),
            "{title:?}"
        );
    }
    assert!(DocumentReference::new("https://example.com/doc.pdf", "application/pdf", None).is_ok());
}

#[test]
fn reading_runs_the_checks_construction_runs() {
    let read: DocumentReference = serde_json::from_value(json!({
        "url": "https://example.com/doc.pdf",
        "mediaType": "application/pdf"
    }))
    .expect("a stored reference");
    assert_eq!(read.title(), None);

    for bad in [
        json!({ "url": "doc.pdf", "mediaType": "application/pdf" }),
        json!({ "url": "https://example.com/doc.pdf", "mediaType": "pdf" }),
        json!({ "url": "https://example.com/doc.pdf", "mediaType": "application/pdf", "title": " " }),
        json!({ "mediaType": "application/pdf" }),
        json!({ "url": "https://example.com/doc.pdf" }),
        json!("https://example.com/doc.pdf"),
    ] {
        assert!(
            serde_json::from_value::<DocumentReference>(bad.clone()).is_err(),
            "{bad}"
        );
    }
}

/// A later build may write a member this one does not know. A fetched passport
/// is signed and cannot be rewritten, so the reference still reads.
#[test]
fn a_member_this_build_does_not_know_is_tolerated() {
    let read: DocumentReference = serde_json::from_value(json!({
        "url": "https://example.com/doc.pdf",
        "mediaType": "application/pdf",
        "language": "en-GB"
    }))
    .expect("an unknown member is ignored");
    assert_eq!(read.url(), "https://example.com/doc.pdf");
}

#[test]
fn a_reference_survives_a_round_trip() {
    let reference = reference();
    let back: DocumentReference =
        serde_json::from_value(serde_json::to_value(&reference).expect("serialises"))
            .expect("reads");
    assert_eq!(back, reference);
}
