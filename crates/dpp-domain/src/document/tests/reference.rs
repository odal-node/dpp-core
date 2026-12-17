//! What a [`DocumentReference`] accepts on the way in and on the way back, and what
//! it writes.

use dpp_rules::common::identifier::WebUrlRejection;
use dpp_rules::common::integrity::IntegrityRejection;
use dpp_rules::common::media_type::MediaTypeRejection;
use serde_json::json;

use super::super::{DocumentReference, DocumentReferenceError};

fn reference() -> DocumentReference {
    DocumentReference::new(
        "https://example.com/docs/declaration.pdf",
        "application/pdf",
        Some("Declaration of conformity".to_owned()),
        None,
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
    let untitled = DocumentReference::new("https://example.com/a", "text/html", None, None)
        .expect("a reference");
    assert_eq!(
        serde_json::to_value(untitled).expect("serialises"),
        json!({ "url": "https://example.com/a", "mediaType": "text/html" })
    );
}

/// A locator is followed and never compared, so the scheme takes any letter case
/// and the link is stored as written.
#[test]
fn the_url_is_a_locator_stored_as_written() {
    let reference =
        DocumentReference::new("HTTPS://Example.com/Doc.PDF", "application/pdf", None, None)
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
                DocumentReference::new(url, "application/pdf", None, None),
                Err(DocumentReferenceError::Url { .. })
            ),
            "{url:?}"
        );
    }
    assert_eq!(
        DocumentReference::new("ftp://example.com/x", "application/pdf", None, None),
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
                DocumentReference::new("https://example.com/doc.pdf", media_type, None, None),
                Err(DocumentReferenceError::MediaType { .. })
            ),
            "{media_type:?}"
        );
    }
    assert_eq!(
        DocumentReference::new("https://example.com/doc.pdf", "pdf", None, None),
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
                Some(title.to_owned()),
                None
            ),
            Err(DocumentReferenceError::BlankTitle),
            "{title:?}"
        );
    }
    assert!(
        DocumentReference::new("https://example.com/doc.pdf", "application/pdf", None, None)
            .is_ok()
    );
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

/// A digest of each length Subresource Integrity gives, as the algorithm prefix and a
/// standard padded base64 string.
const SHA256: &str = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
const SHA384: &str = "sha384-OLBgp1GsljhM2TJ+sbHjaiH9txEUvgdDTAzHv2P24donTt6/529l+9Ua0vFImLlb";
const SHA512: &str = "sha512-z4PhNX7vuL3xVChQ1m2AB9Yg5AULVxXcg/SpIdNs6c5H0NE8XYXysP+DGNKHfuwvY7kxvUdBeoGlODJ6+SfaPg==";

#[test]
fn an_integrity_value_is_stored_as_given_and_written_under_its_key() {
    for integrity in [SHA256, SHA384, SHA512] {
        let reference = DocumentReference::new(
            "https://example.com/doc.pdf",
            "application/pdf",
            None,
            Some(integrity.to_owned()),
        )
        .expect("a reference");
        assert_eq!(reference.integrity(), Some(integrity));
        assert_eq!(
            serde_json::to_value(&reference).expect("serialises"),
            json!({
                "url": "https://example.com/doc.pdf",
                "mediaType": "application/pdf",
                "integrity": integrity
            })
        );
        let back: DocumentReference =
            serde_json::from_value(serde_json::to_value(&reference).expect("serialises"))
                .expect("reads");
        assert_eq!(back, reference);
    }
    // Absent is left out, and a stored null reads as absent.
    let bare = DocumentReference::new("https://example.com/a", "text/html", None, None)
        .expect("a reference");
    assert_eq!(bare.integrity(), None);
    assert!(
        serde_json::to_value(&bare)
            .expect("serialises")
            .get("integrity")
            .is_none()
    );
    let null: DocumentReference = serde_json::from_value(json!({
        "url": "https://example.com/a",
        "mediaType": "text/html",
        "integrity": null
    }))
    .expect("null is absent");
    assert_eq!(null.integrity(), None);
}

/// Two references that differ only in their integrity are two references: the digest is
/// part of what the passport claims about the document.
#[test]
fn the_integrity_is_part_of_the_reference() {
    let with = |integrity: Option<&str>| {
        DocumentReference::new(
            "https://example.com/doc.pdf",
            "application/pdf",
            None,
            integrity.map(str::to_owned),
        )
        .expect("a reference")
    };
    assert_ne!(with(None), with(Some(SHA256)));
    assert_ne!(with(Some(SHA256)), with(Some(SHA384)));
    assert_eq!(with(Some(SHA256)), with(Some(SHA256)));
}

#[test]
fn an_integrity_value_that_is_not_one_hash_is_refused_on_construction_and_on_read() {
    for integrity in [
        "",
        "sha256",
        "sha1-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=",
        "SHA256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=",
        "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU",
        "sha256-47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU=",
        "sha384-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=",
        "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU= ",
        "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU= sha384-x",
        "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=?opt",
    ] {
        assert!(
            matches!(
                DocumentReference::new(
                    "https://example.com/doc.pdf",
                    "application/pdf",
                    None,
                    Some(integrity.to_owned())
                ),
                Err(DocumentReferenceError::Integrity { .. })
            ),
            "{integrity:?}"
        );
        assert!(
            serde_json::from_value::<DocumentReference>(json!({
                "url": "https://example.com/doc.pdf",
                "mediaType": "application/pdf",
                "integrity": integrity
            }))
            .is_err(),
            "{integrity:?}"
        );
    }
    assert_eq!(
        DocumentReference::new(
            "https://example.com/doc.pdf",
            "application/pdf",
            None,
            Some("md5-abc".to_owned())
        ),
        Err(DocumentReferenceError::Integrity {
            integrity: "md5-abc".to_owned(),
            reason: IntegrityRejection::Algorithm,
        })
    );
}
