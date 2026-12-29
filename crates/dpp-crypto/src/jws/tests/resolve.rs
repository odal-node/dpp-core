//! `resolve_verification_key`: which key a JWS names, and everything that must
//! make it name none.
//!
//! The resolver reads the header and the document and never checks a signature,
//! so the tokens here carry a placeholder one. Each rejection is built so that
//! only the rule under test can be the cause: the rest of the document is valid,
//! and a control shows that it resolves.

use base64::Engine;
use ed25519_dalek::SigningKey;
use serde_json::{Value, json};

use super::super::algorithm::KeyAlgorithm;
use super::super::verifier::resolve_verification_key;

const DID: &str = "did:web:issuer.example";

fn public_key() -> Vec<u8> {
    SigningKey::generate(&mut crate::os_rng())
        .verifying_key()
        .as_bytes()
        .to_vec()
}

fn pk(public_key: &[u8]) -> super::super::public_key::PublicKey {
    super::super::public_key::PublicKey::from_bytes(KeyAlgorithm::Ed25519, public_key)
        .expect("an Ed25519 key")
}

fn x(public_key: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(public_key)
}

/// The DID URL of the verification method this crate's builder would give a key.
fn vm_id(public_key: &[u8]) -> String {
    format!("{DID}#{}", pk(public_key).thumbprint_uri())
}

/// A verification method for `public_key`, identified as the builder would.
fn vm(public_key: &[u8]) -> Value {
    json!({
        "id": vm_id(public_key),
        "type": "JsonWebKey",
        "controller": DID,
        "publicKeyJwk": pk(public_key).published_jwk(),
    })
}

fn document(methods: &[Value]) -> Value {
    let ids: Vec<&Value> = methods.iter().map(|m| &m["id"]).collect();
    json!({"id": DID, "verificationMethod": methods, "assertionMethod": ids})
}

/// A token naming `kid` under `alg`. Only the header is read.
fn token(header: &Value) -> String {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    format!("{}.e30.c2ln", b64.encode(header.to_string()))
}

fn naming(kid: &str) -> String {
    token(&json!({"alg": "EdDSA", "kid": kid}))
}

fn flattened_naming(kid: &str) -> String {
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    serde_json::to_string(&json!({
        "protected": b64.encode(json!({"alg": "EdDSA", "kid": kid}).to_string()),
        "payload": "e30",
        "signature": "c2ln",
    }))
    .expect("flattened JWS serializes")
}

/// The control. A rejection below means something only if this resolves.
#[test]
fn a_kid_that_is_a_verification_method_id_resolves_to_its_key() {
    let key = public_key();
    let doc = document(&[vm(&key)]);

    assert_eq!(
        resolve_verification_key(&doc, &naming(&vm_id(&key))),
        Some(pk(&key))
    );
    assert_eq!(
        resolve_verification_key(&doc, &flattened_naming(&vm_id(&key))),
        Some(pk(&key))
    );
}

/// An identifier is the key's own, so a key resolves from wherever it sits in the
/// document. A position in a list is not an identifier: it changes when a revoked
/// key drops out, and a token's `kid` is fixed when it is issued.
#[test]
fn each_key_resolves_by_its_own_identifier_in_any_order() {
    let (older, newer) = (public_key(), public_key());

    for doc in [
        document(&[vm(&newer), vm(&older)]),
        document(&[vm(&older), vm(&newer)]),
    ] {
        assert_eq!(
            resolve_verification_key(&doc, &naming(&vm_id(&older))),
            Some(pk(&older))
        );
        assert_eq!(
            resolve_verification_key(&doc, &naming(&vm_id(&newer))),
            Some(pk(&newer))
        );
    }
}

#[test]
fn a_kid_that_names_no_verification_method_resolves_to_nothing() {
    let key = public_key();
    let doc = document(&[vm(&key)]);
    let thumbprint = pk(&key).thumbprint_uri();

    for kid in [
        // Another key's identifier.
        vm_id(&public_key()),
        // The old fingerprint form, and a position.
        hex::encode(&key),
        format!("{DID}#key-1"),
        // The thumbprint without the DID URL it must be part of.
        thumbprint.clone(),
        // Another DID's method, with the right fragment.
        format!("did:web:other.example#{thumbprint}"),
        String::new(),
    ] {
        assert_eq!(
            resolve_verification_key(&doc, &naming(&kid)),
            None,
            "kid: {kid:?}"
        );
    }
}

/// A token that does not say which key signed it is not verified against one
/// chosen for it, even when the document has only one.
#[test]
fn a_token_without_a_kid_resolves_to_nothing() {
    let key = public_key();
    let doc = document(&[vm(&key)]);

    assert_eq!(
        resolve_verification_key(&doc, &token(&json!({"alg": "EdDSA"}))),
        None
    );
    assert_eq!(
        resolve_verification_key(&doc, &token(&json!({"alg": "EdDSA", "kid": 7}))),
        None
    );
    assert_eq!(resolve_verification_key(&doc, "not-a-jws"), None);
}

/// The verification relationship is checked: a method that is not in
/// `assertionMethod` is not a signer.
#[test]
fn a_method_not_listed_in_assertion_method_is_not_a_signer() {
    let key = public_key();
    let id = vm_id(&key);

    let authentication_only = json!({
        "id": DID,
        "verificationMethod": [vm(&key)],
        "authentication": [id],
        "assertionMethod": [],
    });
    let no_relationship = json!({"id": DID, "verificationMethod": [vm(&key)]});

    for doc in [authentication_only, no_relationship] {
        assert_eq!(resolve_verification_key(&doc, &naming(&id)), None);
    }
}

/// Only `kty: OKP, crv: Ed25519` keys and complete P-256 keys resolve. The identifier is
/// built from the same `x`, so it is the JWK's type and not the identifier that refuses.
#[test]
fn only_an_ed25519_or_p256_jwk_resolves() {
    // The control for the P-256 case: a complete key, named by its own thumbprint and
    // an ES256 header. Removing `y` with everything else aligned must refuse it.
    let p256 = crate::keystore::SigningMaterial::generate(KeyAlgorithm::EcdsaP256).public_key();
    let p256_id = format!("{DID}#{}", p256.thumbprint_uri());
    let es256_kid = token(&json!({"alg": "ES256", "kid": p256_id}));
    let complete =
        json!({"id": p256_id, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": p256.jwk()});
    let mut incomplete = complete.clone();
    incomplete["publicKeyJwk"]
        .as_object_mut()
        .expect("an object")
        .remove("y");
    assert_eq!(
        resolve_verification_key(&document(&[complete]), &es256_kid),
        Some(p256)
    );
    assert_eq!(
        resolve_verification_key(&document(&[incomplete]), &es256_kid),
        None
    );

    let key = public_key();
    let id = vm_id(&key);
    let with = |jwk: Value| {
        document(&[json!({"id": id, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": jwk})])
    };

    for jwk in [
        json!({"kty": "OKP", "crv": "X25519", "x": x(&key)}),
        json!({"x": x(&key)}),
    ] {
        assert_eq!(
            resolve_verification_key(&with(jwk.clone()), &naming(&id)),
            None,
            "{jwk}"
        );
    }
}

/// Bytes that are not the encoding of a point on the curve are no key: they are
/// refused as a bare key, as a JWK and as the key a document names. The identifier
/// is a plain fragment, not a thumbprint, so the curve is the only thing that can
/// refuse. The control is a real key in the same document.
#[test]
fn a_key_that_is_not_a_point_on_the_curve_resolves_to_nothing() {
    let mut flipped = hex::decode(super::common::public_hex("TEST 1")).expect("hex");
    flipped[0] ^= 1;

    let id = format!("{DID}#key-1");
    let with = |bytes: &[u8]| {
        document(&[json!({
            "id": id,
            "type": "JsonWebKey",
            "controller": DID,
            "publicKeyJwk": {"kty": "OKP", "crv": "Ed25519", "x": x(bytes)},
        })])
    };

    let real = public_key();
    assert_eq!(
        resolve_verification_key(&with(&real), &naming(&id)),
        Some(pk(&real)),
        "the control"
    );

    for bytes in [vec![7u8; 32], flipped] {
        assert_eq!(
            super::super::public_key::PublicKey::from_bytes(KeyAlgorithm::Ed25519, &bytes).err(),
            Some(super::super::error::PublicKeyError::Ed25519)
        );
        let jwk = json!({"kty": "OKP", "crv": "Ed25519", "x": x(&bytes)});
        assert_eq!(super::super::public_key::PublicKey::from_jwk(&jwk), None);
        assert_eq!(resolve_verification_key(&with(&bytes), &naming(&id)), None);
    }
}

/// An identifier that claims to be derived from a key is held to it. A document
/// that files one key under another key's thumbprint would otherwise let that
/// key answer to the other's `kid`.
#[test]
fn a_key_filed_under_another_keys_thumbprint_resolves_to_nothing() {
    let (key, other) = (public_key(), public_key());
    let jwk = pk(&key).published_jwk();

    for id in [vm_id(&other), format!("{DID}#")] {
        let doc = document(&[
            json!({"id": id, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": jwk}),
        ]);
        assert_eq!(resolve_verification_key(&doc, &naming(&id)), None, "{id}");
    }

    // An identifier with no fragment at all.
    let doc = document(&[
        json!({"id": DID, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": jwk}),
    ]);
    assert_eq!(resolve_verification_key(&doc, &naming(DID)), None);
}

/// A document written by someone else names its keys as it likes. A fragment
/// that does not claim to be a thumbprint is a name, absolute or relative to the
/// document, and resolves like any other.
#[test]
fn a_fragment_that_is_not_a_thumbprint_is_taken_as_a_name() {
    let key = public_key();
    let jwk = pk(&key).published_jwk();
    let absolute = format!("{DID}#key-1");

    for (id, reference) in [
        (absolute.as_str(), absolute.as_str()),
        ("#key-1", "#key-1"),
        ("#key-1", absolute.as_str()),
        (absolute.as_str(), "#key-1"),
    ] {
        let doc = json!({
            "id": DID,
            "verificationMethod": [
                {"id": id, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": jwk},
            ],
            "assertionMethod": [reference],
        });
        assert_eq!(
            resolve_verification_key(&doc, &naming(&absolute)),
            Some(pk(&key)),
            "id {id:?}, referenced as {reference:?}"
        );
    }
}

/// Controlled Identifiers v1.0 §3.3: the document must be the one the `kid`
/// names, and the method's controller must be that document. A document vouches
/// for its own keys only, so a method it lists under another DID, or for another
/// controller, is not one it can be relied on for.
#[test]
fn a_document_vouches_only_for_its_own_keys() {
    let key = public_key();
    let id = vm_id(&key);

    let mut filed_under_another_document = document(&[vm(&key)]);
    filed_under_another_document["id"] = json!("did:web:other.example");

    let mut controlled_by_another = vm(&key);
    controlled_by_another["controller"] = json!("did:web:other.example");

    let mut no_controller = vm(&key);
    no_controller
        .as_object_mut()
        .expect("object")
        .remove("controller");

    let mut no_document_id = document(&[vm(&key)]);
    no_document_id.as_object_mut().expect("object").remove("id");

    for doc in [
        filed_under_another_document,
        document(&[controlled_by_another]),
        document(&[no_controller]),
        no_document_id,
    ] {
        assert_eq!(resolve_verification_key(&doc, &naming(&id)), None, "{doc}");
    }
}

/// A key that declares what it is for is held to it: the JWS `alg` must be the
/// same string. A key that declares nothing accepts either spelling.
#[test]
fn a_jwk_that_declares_an_alg_binds_the_jws_to_it() {
    let key = public_key();
    let id = vm_id(&key);
    let with_alg = |declared: Option<&str>| {
        let mut jwk = pk(&key).published_jwk();
        match declared {
            Some(alg) => jwk["alg"] = json!(alg),
            None => {
                jwk.as_object_mut().expect("object").remove("alg");
            }
        }
        document(&[json!({"id": id, "type": "JsonWebKey", "controller": DID, "publicKeyJwk": jwk})])
    };
    let resolves = |doc: &Value, alg: &str| {
        resolve_verification_key(doc, &token(&json!({"alg": alg, "kid": id}))).is_some()
    };

    let declares_eddsa = with_alg(Some("EdDSA"));
    assert!(resolves(&declares_eddsa, "EdDSA"));
    assert!(!resolves(&declares_eddsa, "Ed25519"));

    let declares_ed25519 = with_alg(Some("Ed25519"));
    assert!(resolves(&declares_ed25519, "Ed25519"));
    assert!(!resolves(&declares_ed25519, "EdDSA"));

    let declares_nothing = with_alg(None);
    assert!(resolves(&declares_nothing, "EdDSA"));
    assert!(resolves(&declares_nothing, "Ed25519"));
}

/// The same method with its key written as a `publicKeyMultibase`, which is how most
/// tools outside this crate write one.
fn multikey_vm(public_key: &[u8]) -> Value {
    json!({
        "id": vm_id(public_key),
        "type": "Multikey",
        "controller": DID,
        "publicKeyMultibase": pk(public_key).multikey(),
    })
}

#[test]
fn a_key_written_as_a_multikey_resolves() {
    let key = public_key();
    let doc = document(&[multikey_vm(&key)]);
    assert_eq!(
        resolve_verification_key(&doc, &naming(&vm_id(&key))),
        Some(pk(&key))
    );
}

/// A thumbprint in the identifier is held to the key, however the key is written.
#[test]
fn a_multikey_under_another_keys_thumbprint_does_not_resolve() {
    let (key, other) = (public_key(), public_key());
    let mut vm = multikey_vm(&key);
    vm["publicKeyMultibase"] = json!(pk(&other).multikey());
    let doc = document(&[vm]);
    assert_eq!(resolve_verification_key(&doc, &naming(&vm_id(&key))), None);
}

/// Controlled Identifiers v1.0 §2.2.1 forbids both in one method, even when they agree.
#[test]
fn a_method_that_gives_its_key_twice_does_not_resolve() {
    let key = public_key();
    let mut vm = multikey_vm(&key);
    vm["publicKeyJwk"] = pk(&key).published_jwk();
    let doc = document(&[vm]);
    assert_eq!(resolve_verification_key(&doc, &naming(&vm_id(&key))), None);
}

/// A key is used for what its JWK says it is for. One that is marked for encryption, or
/// whose operations leave out `verify`, verifies nothing, however sound the signature. A
/// member that is not what RFC 7517 §4.2 and §4.3 define is not taken for an allowance.
#[test]
fn a_key_marked_for_another_purpose_resolves_to_nothing() {
    let key = public_key();
    let id = format!("{DID}#key-1");
    let resolved = |purpose: serde_json::Value| {
        let mut jwk = json!({"kty": "OKP", "crv": "Ed25519", "x": x(&key)});
        for (name, value) in purpose.as_object().expect("members") {
            jwk[name] = value.clone();
        }
        let document = document(&[json!({
            "id": id,
            "type": "JsonWebKey",
            "controller": DID,
            "publicKeyJwk": jwk,
        })]);
        resolve_verification_key(&document, &naming(&id))
    };

    for allowed in [
        json!({}),
        json!({"use": "sig"}),
        json!({"key_ops": ["verify"]}),
        json!({"key_ops": ["sign", "verify"]}),
        json!({"use": "sig", "key_ops": ["verify"]}),
    ] {
        assert_eq!(resolved(allowed.clone()), Some(pk(&key)), "{allowed}");
    }
    for refused in [
        json!({"use": "enc"}),
        json!({"use": "SIG"}),
        json!({"use": ""}),
        json!({"use": null}),
        json!({"use": ["sig"]}),
        json!({"key_ops": ["encrypt"]}),
        json!({"key_ops": ["sign"]}),
        json!({"key_ops": []}),
        json!({"key_ops": "verify"}),
        json!({"key_ops": ["verify", 1]}),
        json!({"use": "enc", "key_ops": ["verify"]}),
        json!({"use": "sig", "key_ops": ["encrypt"]}),
    ] {
        assert_eq!(resolved(refused.clone()), None, "{refused}");
    }
}
