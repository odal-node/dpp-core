//! What a [`DocumentList`] accepts on the way in and on the way back, and what it writes.

use serde_json::json;

use super::super::{DocumentList, DocumentListError, DocumentReference};

fn reference(name: &str) -> DocumentReference {
    DocumentReference::new(
        format!("https://example.com/docs/{name}.pdf"),
        "application/pdf",
        None,
        None,
    )
    .expect("a reference")
}

#[test]
fn a_list_keeps_its_references_in_the_order_given() {
    let list = DocumentList::new(vec![reference("b"), reference("a"), reference("c")])
        .expect("three different references");
    let urls: Vec<&str> = list.as_slice().iter().map(DocumentReference::url).collect();
    assert_eq!(
        urls,
        [
            "https://example.com/docs/b.pdf",
            "https://example.com/docs/a.pdf",
            "https://example.com/docs/c.pdf"
        ]
    );
}

#[test]
fn an_empty_list_states_nothing_and_is_refused() {
    assert_eq!(DocumentList::new(Vec::new()), Err(DocumentListError::Empty));
    assert!(serde_json::from_value::<DocumentList>(json!([])).is_err());
}

#[test]
fn a_repeated_reference_is_refused_at_the_position_of_the_repeat() {
    assert_eq!(
        DocumentList::new(vec![reference("a"), reference("b"), reference("a")]),
        Err(DocumentListError::Repeated { at: 2 })
    );
    assert_eq!(
        DocumentList::new(vec![reference("a"), reference("a"), reference("a")]),
        Err(DocumentListError::Repeated { at: 1 })
    );
    let repeated = json!([
        { "url": "https://example.com/docs/a.pdf", "mediaType": "application/pdf" },
        { "url": "https://example.com/docs/a.pdf", "mediaType": "application/pdf" }
    ]);
    assert!(serde_json::from_value::<DocumentList>(repeated).is_err());
}

/// Two references that differ in any member are two references, as they are to the schema.
#[test]
fn references_that_differ_in_any_member_are_different() {
    let url = "https://example.com/docs/a.pdf";
    let digest = "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=";
    let new = |media_type: &str, title: Option<&str>, integrity: Option<&str>| {
        DocumentReference::new(
            url,
            media_type,
            title.map(str::to_owned),
            integrity.map(str::to_owned),
        )
        .expect("a reference")
    };
    assert!(
        DocumentList::new(vec![
            new("application/pdf", None, None),
            new("text/html", None, None),
            new("application/pdf", Some("A"), None),
            new("application/pdf", None, Some(digest)),
        ])
        .is_ok()
    );
}

/// Where several references repeat, the first repeat in order is named, and a long list of
/// distinct references is checked in one pass.
#[test]
fn the_first_repeat_is_named_when_several_repeat() {
    assert_eq!(
        DocumentList::new(vec![
            reference("a"),
            reference("b"),
            reference("b"),
            reference("a")
        ]),
        Err(DocumentListError::Repeated { at: 2 })
    );
    let distinct: Vec<_> = (0..2_000).map(|n| reference(&format!("doc-{n}"))).collect();
    assert_eq!(
        DocumentList::new(distinct)
            .expect("all distinct")
            .as_slice()
            .len(),
        2_000
    );
}

/// The list is the array it holds on the wire, and a lone object is not a list.
#[test]
fn a_list_is_written_and_read_as_a_plain_array() {
    let list = DocumentList::new(vec![reference("a"), reference("b")]).expect("two references");
    let written = serde_json::to_value(&list).expect("serialises");
    assert_eq!(
        written,
        json!([
            { "url": "https://example.com/docs/a.pdf", "mediaType": "application/pdf" },
            { "url": "https://example.com/docs/b.pdf", "mediaType": "application/pdf" }
        ])
    );
    let back: DocumentList = serde_json::from_value(written).expect("reads");
    assert_eq!(back, list);
    assert!(
        serde_json::from_value::<DocumentList>(
            json!({ "url": "https://example.com/docs/a.pdf", "mediaType": "application/pdf" })
        )
        .is_err()
    );
}
