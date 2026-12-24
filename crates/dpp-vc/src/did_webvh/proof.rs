//! The signature on a log entry: a W3C Data Integrity proof, `eddsa-jcs-2022`.

use dpp_crypto::jws::{KeyAlgorithm, PublicKey, canonicalize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use super::LogEntryError;

/// The most characters 64 bytes have in base58btc, and the `z` before them.
const MAX_PROOF_VALUE_LEN: usize = 89;

/// Check that `proof` is a signature over `unsigned`, the entry without its proofs, by one
/// of the keys in `authorized`.
///
/// The proof names its key as `did:key:<key>#<key>`. The key is taken from there, and has
/// to be in `authorized` letter for letter. The method allows one cryptosuite, so one that
/// names another is refused whatever its signature.
pub(super) fn check(
    proof: &Value,
    unsigned: &Map<String, Value>,
    authorized: &[String],
) -> Result<(), LogEntryError> {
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
    if !authorized.iter().any(|key| key == multikey) {
        return Err(LogEntryError::UnauthorizedKey);
    }
    let key = PublicKey::from_multikey(multikey)
        .filter(|key| key.algorithm() == KeyAlgorithm::Ed25519)
        .ok_or(LogEntryError::Proof)?;

    let signature = signature
        .as_str()
        .filter(|text| text.len() <= MAX_PROOF_VALUE_LEN)
        .and_then(|text| bs58::decode(text.strip_prefix('z')?).into_vec().ok())
        .ok_or(LogEntryError::Proof)?;
    let mut signed = hash(&options)?;
    signed.extend(hash(unsigned)?);
    if key.verify(&signed, &signature) {
        Ok(())
    } else {
        Err(LogEntryError::Proof)
    }
}

/// The SHA-256 of an object's canonical form.
fn hash(object: &Map<String, Value>) -> Result<Vec<u8>, LogEntryError> {
    let bytes = canonicalize(&Value::Object(object.clone())).map_err(|_| LogEntryError::Proof)?;
    Ok(Sha256::digest(bytes).to_vec())
}
