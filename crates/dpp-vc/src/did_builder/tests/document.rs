//! `build_did_document` on a recorded key that names no point of its algorithm.
//!
//! The document is refused where the key is read. It is not published with an identifier
//! derived from bytes that name no key.

use dpp_crypto::keystore::{KeyBackend, KeyStore, MemoryKeyStore};

use crate::did_builder::build_did_document;
use crate::test_support::{
    EVERY_ALGORITHM, EditedRecords, RevokedMeanwhile, not_a_point_hex, temp_store_with,
};

const KEY_ID: &str = "did-issuer";
const BASE_URL: &str = "https://issuer.example";

/// The recorded `verifying_key_hex` of the store's current key.
fn current_hex(store: &KeyStore) -> String {
    store
        .public_key(KEY_ID)
        .expect("current key")
        .verifying_key_hex
}

#[test]
fn a_current_key_that_is_not_a_point_is_refused_by_the_did_document() {
    for algorithm in EVERY_ALGORITHM {
        let store = temp_store_with("did-off-curve-current", KEY_ID, algorithm);
        assert!(
            build_did_document(&store, BASE_URL, KEY_ID).is_ok(),
            "{algorithm:?}: the control key is a point"
        );

        let edited = EditedRecords {
            store: &store,
            current_hex: Some(not_a_point_hex(algorithm, &current_hex(&store))),
            archived_hex: None,
        };
        assert!(
            build_did_document(&edited, BASE_URL, KEY_ID).is_err(),
            "{algorithm:?}: a current key that is not a point is refused"
        );
    }
}

#[test]
fn an_archived_key_that_is_not_a_point_is_refused_by_the_did_document() {
    for algorithm in EVERY_ALGORITHM {
        let store = temp_store_with("did-off-curve-archived", KEY_ID, algorithm);
        let archived = current_hex(&store);
        store.rotate_key(KEY_ID).expect("rotate");
        assert!(
            build_did_document(&store, BASE_URL, KEY_ID).is_ok(),
            "{algorithm:?}: the control key is a point"
        );

        let edited = EditedRecords {
            store: &store,
            current_hex: None,
            archived_hex: Some(not_a_point_hex(algorithm, &archived)),
        };
        assert!(
            build_did_document(&edited, BASE_URL, KEY_ID).is_err(),
            "{algorithm:?}: an archived key that is not a point is refused"
        );
    }
}

/// A key that is revoked while a document is being made is not in it, and its successor is.
/// The one for SD-JWT VC verifiers is made from the same keys.
#[test]
fn a_key_revoked_while_the_document_is_made_is_not_listed() {
    let documents: [fn(&RevokedMeanwhile) -> serde_json::Value; 2] = [
        |backend| build_did_document(backend, BASE_URL, KEY_ID).expect("a document"),
        |backend| crate::sd_jwt_vc::build_issuer_metadata(backend, BASE_URL, KEY_ID).expect("one"),
    ];
    for document in documents {
        let store = MemoryKeyStore::new();
        let stolen = store.generate_key(KEY_ID).expect("a key").public_key();
        let backend = RevokedMeanwhile {
            store,
            done: false.into(),
        };
        let text = document(&backend).to_string();
        let successor = backend.store.load_key(KEY_ID).expect("a key").public_key();
        assert!(!text.contains(&stolen.thumbprint_uri()), "{text}");
        assert!(text.contains(&successor.thumbprint_uri()), "{text}");
    }
}
