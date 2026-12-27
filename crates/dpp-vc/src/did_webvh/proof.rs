//! The signature on a log entry: a W3C Data Integrity proof, `eddsa-jcs-2022`.

use dpp_crypto::jws::{KeyAlgorithm, PublicKey, canonicalize};
use dpp_crypto::keystore::{KeyEntry, SignError};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::LogEntryError;

/// The most characters 64 bytes have in base58btc, and the `z` before them.
const MAX_PROOF_VALUE_LEN: usize = 89;

/// Check that `proof` is a signature over `unsigned` by one of the keys in `authorized`, and
/// return that key. For an entry, `unsigned` is the entry without its proofs.
///
/// The proof names its key as `did:key:<key>#<key>`. The key is taken from there, and has
/// to be in `authorized` letter for letter. The method allows one cryptosuite, so one that
/// names another is refused whatever its signature.
pub(super) fn check<'a>(
    proof: &Value,
    unsigned: &Map<String, Value>,
    authorized: &'a [String],
) -> Result<&'a str, LogEntryError> {
    let mut options = proof.as_object().ok_or(LogEntryError::Proof)?.clone();
    let signature = options.remove("proofValue").ok_or(LogEntryError::Proof)?;
    let is = |name: &str, value: &str| options.get(name).is_some_and(|v| v == value);
    let expected = is("type", "DataIntegrityProof")
        && is("cryptosuite", "eddsa-jcs-2022")
        && is("proofPurpose", "assertionMethod")
        // A proof with a context needs an entry with that context, and an entry has none.
        && !options.contains_key("@context");
    if !expected {
        return Err(LogEntryError::Proof);
    }

    let named = options.get("verificationMethod").and_then(Value::as_str);
    let named = named
        .and_then(|url| url.strip_prefix("did:key:")?.split_once('#'))
        .filter(|(key, fragment)| key == fragment);
    let (multikey, _) = named.ok_or(LogEntryError::Proof)?;
    let authorized = authorized.iter().find(|key| *key == multikey);
    let authorized = authorized.ok_or(LogEntryError::UnauthorizedKey)?;
    let key = PublicKey::from_multikey(multikey)
        .filter(|key| key.algorithm() == KeyAlgorithm::Ed25519)
        .ok_or(LogEntryError::Proof)?;

    let signature = signature
        .as_str()
        .filter(|text| text.len() <= MAX_PROOF_VALUE_LEN)
        .and_then(|text| bs58::decode(text.strip_prefix('z')?).into_vec().ok())
        .ok_or(LogEntryError::Proof)?;
    let signed = signed_bytes(&options, unsigned).ok_or(LogEntryError::Proof)?;
    if key.verify(&signed, &signature) {
        Ok(authorized)
    } else {
        Err(LogEntryError::Proof)
    }
}

/// The proof [`check`] accepts, by `signer`, an Ed25519 key.
pub(super) fn create(
    signer: &KeyEntry,
    unsigned: &Map<String, Value>,
    created: &str,
) -> Result<Value, SignError> {
    let multikey = signer.public_key().multikey();
    let mut proof = json!({
        "type": "DataIntegrityProof",
        "cryptosuite": "eddsa-jcs-2022",
        "proofPurpose": "assertionMethod",
        "verificationMethod": format!("did:key:{multikey}#{multikey}"),
        "created": created,
    });
    let signed = proof.as_object().and_then(|o| signed_bytes(o, unsigned));
    let signed =
        signed.ok_or_else(|| SignError::Backend("the entry has no canonical form".to_owned()))?;
    let signature = bs58::encode(signer.sign(&signed)?).into_string();
    proof["proofValue"] = Value::String(format!("z{signature}"));
    Ok(proof)
}

/// What a proof signs: the hash of its own settings and the hash of the entry, each in its
/// canonical form.
fn signed_bytes(options: &Map<String, Value>, unsigned: &Map<String, Value>) -> Option<Vec<u8>> {
    let hash = |object: &Map<String, Value>| {
        let bytes = canonicalize(&Value::Object(object.clone())).ok()?;
        Some(Sha256::digest(bytes))
    };
    Some([hash(options)?, hash(unsigned)?].concat())
}
