//! From a public key to its `did:key`, and from there to the DID document.

use dpp_crypto::jws::PublicKey;
use serde_json::{Value, json};

/// The prefix of every `did:key` DID.
const PREFIX: &str = "did:key:";

/// The `did:key` DID of `key`.
///
/// A token it signs names the key by the DID, `#`, and the same Multikey again, which is
/// the identifier [`did_key_document`] gives it.
#[must_use]
pub fn did_key_for(key: &PublicKey) -> String {
    format!("{PREFIX}{}", key.multikey())
}

/// The DID document a `did:key` DID stands for, for
/// [`resolve_verification_key`](dpp_crypto::jws::resolve_verification_key).
///
/// It lists the one key, for signing and for authentication. `None` when the DID is not a
/// `did:key`, or its key is not one [`PublicKey::from_multikey`] reads. The method also
/// has the document derive an encryption key from an Ed25519 one; nothing here encrypts to
/// a DID, so that is left out.
#[must_use]
pub fn did_key_document(did: &str) -> Option<Value> {
    let multikey = did.strip_prefix(PREFIX)?;
    PublicKey::from_multikey(multikey)?;
    let id = format!("{did}#{multikey}");
    Some(json!({
        "@context": [
            "https://www.w3.org/ns/did/v1",
            "https://www.w3.org/ns/cid/v1"
        ],
        "id": did,
        "verificationMethod": [{
            "id": id,
            "type": "Multikey",
            "controller": did,
            "publicKeyMultibase": multikey,
        }],
        "assertionMethod": [id],
        "authentication": [id],
    }))
}
