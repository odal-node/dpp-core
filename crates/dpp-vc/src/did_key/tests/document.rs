//! A `did:key`, from the key to a verified token.

use dpp_crypto::jws::{KeyAlgorithm, resolve_verification_key, signer::sign, verify_jws};
use dpp_crypto::keystore::{KeyBackend, MemoryKeyStore};
use serde_json::json;

use super::super::{did_key_document, did_key_for};

#[test]
fn a_token_verifies_with_nothing_but_the_did() {
    for algorithm in [
        KeyAlgorithm::Ed25519,
        KeyAlgorithm::EcdsaP256,
        KeyAlgorithm::EcdsaP384,
        KeyAlgorithm::EcdsaP521,
    ] {
        let store = MemoryKeyStore::default();
        store.generate_key_with("maker", algorithm).expect("a key");
        let key = store.load_key("maker").expect("the key").public_key();
        let did = did_key_for(&key);
        let kid = format!("{did}#{}", key.multikey());
        let token = sign(&store, "maker", &json!({"a": 1}), &kid).expect("a token");

        let document = did_key_document(&did).expect("a document");
        let resolved = resolve_verification_key(&document, &token);
        assert_eq!(resolved.as_ref(), Some(&key));
        assert!(verify_jws(&token, &key).is_ok());

        store.generate_key("somebody").expect("a key");
        let other = store.load_key("somebody").expect("the key").public_key();
        let other = did_key_document(&did_key_for(&other)).expect("a document");
        assert_eq!(resolve_verification_key(&other, &token), None);
    }
}

#[test]
fn what_is_not_a_did_key_has_no_document() {
    let good = "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK";
    assert!(did_key_document(good).is_some(), "the control");
    for did in [
        "",
        "did:key:",
        "did:web:example.com",
        "DID:KEY:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK",
        "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2do",
        "did:key:z6MkhaXgBZDvotDkL5257faiztiGiC2QtKLGpbnnEGta2doK#key-1",
    ] {
        assert_eq!(did_key_document(did), None, "{did:?}");
    }
}
