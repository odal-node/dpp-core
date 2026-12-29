//! JWS compact and flattened JSON serialization verifier, algorithm-bound: the
//! key decides the algorithm and the protected header may only confirm it.

use base64::Engine;
use serde::Deserialize;
use serde::de::{Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

use super::algorithm::{JWK_THUMBPRINT_URI_PREFIX, KeyAlgorithm};
use super::error::{JwsError, SignatureLengthError};
use super::header_refusal::HeaderRefusal;
use super::public_key::PublicKey;

const B64: base64::engine::general_purpose::GeneralPurpose =
    base64::engine::general_purpose::URL_SAFE_NO_PAD;

#[derive(Deserialize)]
struct FlattenedJws {
    #[serde(default)]
    protected: OptionalField<String>,
    #[serde(default)]
    header: OptionalField<UniqueObject>,
    #[serde(default)]
    signatures: OptionalField<Value>,
    payload: String,
    signature: String,
}

struct OptionalField<T>(Option<T>);

impl<T> Default for OptionalField<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for OptionalField<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        T::deserialize(deserializer).map(|value| Self(Some(value)))
    }
}

#[derive(Clone)]
struct UniqueObject(Map<String, Value>);

struct UniqueValue(Value);

impl<'de> Deserialize<'de> for UniqueValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(UniqueValueVisitor)
    }
}

struct UniqueValueVisitor;

impl<'de> Visitor<'de> for UniqueValueVisitor {
    type Value = UniqueValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value with unique object member names")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Number(value.into())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: serde::de::Error,
    {
        serde_json::Number::from_f64(value)
            .map(Value::Number)
            .map(UniqueValue)
            .ok_or_else(|| E::custom("non-finite JSON number"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::String(value)))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(UniqueValue(Value::Null))
    }

    fn visit_seq<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(UniqueValue(value)) = access.next_element()? {
            values.push(value);
        }
        Ok(UniqueValue(Value::Array(values)))
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut object = Map::new();
        while let Some((name, UniqueValue(value))) = access.next_entry()? {
            if object.contains_key(&name) {
                return Err(A::Error::custom(format!(
                    "duplicate object member {name:?}"
                )));
            }
            object.insert(name, value);
        }
        Ok(UniqueValue(Value::Object(object)))
    }
}

pub(crate) fn parse_unique_json(input: &[u8]) -> Option<Value> {
    let mut deserializer = serde_json::Deserializer::from_slice(input);
    let UniqueValue(value) = UniqueValue::deserialize(&mut deserializer).ok()?;
    deserializer.end().ok()?;
    Some(value)
}

pub(crate) struct FlattenedJwsParts {
    pub(crate) protected: String,
    pub(crate) header: Option<Map<String, Value>>,
    pub(crate) payload: String,
    pub(crate) signature: String,
}

impl<'de> Deserialize<'de> for UniqueObject {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct UniqueObjectVisitor;

        impl<'de> Visitor<'de> for UniqueObjectVisitor {
            type Value = UniqueObject;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an object with unique member names")
            }

            fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut object = Map::new();
                while let Some((name, UniqueValue(value))) =
                    access.next_entry::<String, UniqueValue>()?
                {
                    if object.contains_key(&name) {
                        return Err(A::Error::custom(format!(
                            "duplicate object member {name:?}"
                        )));
                    }
                    object.insert(name, value);
                }
                Ok(UniqueObject(object))
            }
        }

        deserializer.deserialize_map(UniqueObjectVisitor)
    }
}

/// Verify a **compact** JWS under `key`.
///
/// Returns `Ok(())` when the signature and serialization are valid, or a [`JwsError`]
/// naming why it was refused. A protected header that names a critical extension (`crit`,
/// RFC 7515 clause 4.1.11), or whose `alg` is not the key's algorithm, is refused as
/// [`JwsError::HeaderRefused`].
///
/// # Flattened JWS JSON Serialization is refused here
///
/// A flattened JWS answers [`JwsError::JsonSerialization`] even when its signature is
/// genuine, and that is deliberate. This function returns a verdict and nothing the
/// verdict covers, so every caller goes on to read the payload out of the same string,
/// usually by splitting it on `.`. In the JSON form the signed members are not the only
/// text in the string: an unprotected `header`, or a member this verifier ignores, can
/// hold `.<base64url>.` and be read as the payload of a token whose signature covers
/// something else. A caller cannot be told from here to stop doing that, so the verdict
/// for that form is withheld. Use [`verify_jws_with_payload`], which returns the bytes
/// the signature covers.
///
/// # Errors
/// [`JwsError`], one variant per refusal.
pub fn verify_jws(jws: &str, key: &PublicKey) -> Result<(), JwsError> {
    if is_json_serialization(jws) {
        return Err(JwsError::JsonSerialization);
    }
    verify_jws_with_payload(jws, key).map(drop)
}

/// Verify a compact JWS or flattened JWS JSON Serialization and return its
/// authenticated, decoded payload bytes.
///
/// The returned bytes are the only payload a caller may act on: they are what the
/// signature covers, whereas the text of a flattened JWS carries members (the unprotected
/// `header`, unknown top-level members) that the signature does not.
///
/// A protected header that names a critical extension, whose `alg` is not the key's
/// algorithm, or that conflicts with the unprotected header is refused. The payload is
/// decoded only after the signature verifies, so [`JwsError::BadPayload`] means a signed
/// payload that is not base64url.
///
/// # Errors
/// [`JwsError`], one variant per refusal.
pub fn verify_jws_with_payload(jws: &str, key: &PublicKey) -> Result<Vec<u8>, JwsError> {
    if is_json_serialization(jws) {
        let flattened = parse_flattened_jws(jws).ok_or(JwsError::MalformedFlattened)?;
        return verify_signature(
            &flattened.protected,
            &flattened.payload,
            &flattened.signature,
            key,
        );
    }

    let mut parts = jws.split('.');
    let (Some(protected), Some(payload), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(JwsError::MalformedCompact);
    };

    verify_signature(protected, payload, signature, key)
}

/// Whether `jws` is JSON text rather than a compact serialization. A compact JWS is
/// three base64url segments, so it cannot begin with `{`.
fn is_json_serialization(jws: &str) -> bool {
    jws.trim_start().starts_with('{')
}

pub(crate) fn parse_flattened_jws(jws: &str) -> Option<FlattenedJwsParts> {
    let flattened = serde_json::from_str::<FlattenedJws>(jws).ok()?;
    if flattened.signatures.0.is_some() {
        return None;
    }
    let protected = flattened.protected.0?;
    let protected_header = decode_protected_header(&protected)?;
    let header = flattened.header.0.map(|UniqueObject(header)| header);
    if header.as_ref().is_some_and(|unprotected| {
        unprotected.contains_key("crit")
            || unprotected.contains_key("b64")
            || unprotected
                .keys()
                .any(|name| protected_header.0.contains_key(name))
    }) {
        return None;
    }

    Some(FlattenedJwsParts {
        protected,
        header,
        payload: flattened.payload,
        signature: flattened.signature,
    })
}

fn verify_signature(
    protected: &str,
    payload: &str,
    signature: &str,
    key: &PublicKey,
) -> Result<Vec<u8>, JwsError> {
    // The key names its algorithm; the protected header may only confirm it.
    // This rejects `alg:none`, substitution downgrades, and unsupported `crit`.
    if let Some(refusal) = header_refusal_for_segment(protected, key.algorithm()) {
        return Err(JwsError::HeaderRefused(refusal));
    }
    let signing_input = format!("{protected}.{payload}");
    let sig_bytes = B64.decode(signature).map_err(|_| JwsError::BadBase64)?;
    let expected = key.algorithm().signature_len();
    if sig_bytes.len() != expected {
        return Err(JwsError::SignatureLength(SignatureLengthError {
            algorithm: key.algorithm(),
            expected,
            actual: sig_bytes.len(),
        }));
    }

    if !key.verify(signing_input.as_bytes(), &sig_bytes) {
        return Err(JwsError::SignatureDoesNotVerify);
    }
    B64.decode(payload).map_err(|_| JwsError::BadPayload)
}

/// The absolute form of an identifier inside the document `document_id`: a
/// fragment-only reference (`#…`) is resolved against the document, and anything
/// else is already absolute. Controlled Identifiers compares verification
/// methods by their absolute URL, and documents written by others do use the
/// relative form.
fn absolute(document_id: &str, id: &str) -> String {
    if id.starts_with('#') {
        format!("{document_id}{id}")
    } else {
        id.to_owned()
    }
}

/// Whether `assertionMethod` — the verification relationship that permits
/// signing credentials and passports — references the method `vm_id`.
fn is_assertion_method(did_document: &serde_json::Value, document_id: &str, vm_id: &str) -> bool {
    did_document
        .get("assertionMethod")
        .and_then(serde_json::Value::as_array)
        .is_some_and(|refs| {
            refs.iter()
                .filter_map(serde_json::Value::as_str)
                .any(|r| absolute(document_id, r) == vm_id)
        })
}

/// Why the protected header of JWS `jws` may not be acted on, or
/// `None` when it may: it names no critical extension, and its `alg` is exactly
/// the algorithm the signing key is recorded as using. Compact JWS and flattened
/// JWS JSON Serialization are both supported.
///
/// **`crit`.** RFC 7515 clause 4.1.11 says a JWS whose `crit` lists an
/// extension the recipient does not understand is invalid, and the recipient
/// must reject it. This crate understands none, so a `crit` of any shape is
/// refused rather than inspected. That also covers the shapes the clause forbids
/// a producer to emit (an empty list, a registered parameter, a repeated name),
/// which a recipient may treat as invalid. Ignoring `crit` instead would accept
/// a token its producer marked "do not process this unless you understand the
/// extension", for example one whose signing input is built differently.
///
/// **`alg`.** The header does not get a vote in which algorithm is used — it is
/// checked *against* the key. With one algorithm in the allowlist this is
/// equivalent to pinning; with two it is the difference between a verifier and
/// an algorithm-confusion oracle, which is why it is written this way now rather
/// than later. Refused for a missing `alg`, `alg:none`, or anything outside the
/// allowlist. This verifier also refuses `b64` values other than `true`, since
/// it supports only the base64url-encoded payload form, and checks that the
/// payload segment is valid base64url.
///
/// [`verify_jws`] returns the refusal as [`JwsError::HeaderRefused`]. This helper
/// remains useful when a caller needs to inspect a protected header without
/// verifying its signature.
#[must_use]
pub fn header_refusal(jws: &str, expected: KeyAlgorithm) -> Option<HeaderRefusal> {
    let Some(header_b64) = protected_segment(jws) else {
        return Some(HeaderRefusal::Unreadable);
    };
    header_refusal_for_segment(&header_b64, expected)
}

fn header_refusal_for_segment(header_b64: &str, expected: KeyAlgorithm) -> Option<HeaderRefusal> {
    let Some(UniqueObject(header)) = decode_protected_header(header_b64) else {
        return Some(HeaderRefusal::Unreadable);
    };
    if header.contains_key("crit") {
        return Some(HeaderRefusal::Critical);
    }
    if header
        .get("b64")
        .is_some_and(|value| value != &Value::Bool(true))
    {
        return Some(HeaderRefusal::UnsupportedParameter {
            name: "b64".to_owned(),
        });
    }
    let alg = header.get("alg").and_then(serde_json::Value::as_str);
    if alg.and_then(KeyAlgorithm::from_jose_alg) == Some(expected) {
        None
    } else {
        Some(HeaderRefusal::Algorithm {
            found: alg.map(str::to_owned),
        })
    }
}

fn decode_protected_header(header_b64: &str) -> Option<UniqueObject> {
    let bytes = B64.decode(header_b64).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn protected_segment(jws: &str) -> Option<String> {
    if is_json_serialization(jws) {
        parse_flattened_jws(jws).map(|flattened| flattened.protected)
    } else {
        jws.split('.').next().map(str::to_owned)
    }
}

/// Extract the `kid` field from the JWS protected header.
///
/// Returns `None` if the JWS is malformed or the header contains no `kid`.
pub fn extract_kid_from_jws(jws: &str) -> Option<String> {
    let header_b64 = protected_segment(jws)?;
    let UniqueObject(header) = decode_protected_header(&header_b64)?;
    header.get("kid")?.as_str().map(String::from)
}

/// Resolve the public key a JWS names, from its issuer's DID document: the key
/// of the verification method the `kid` identifies, with its algorithm.
///
/// The `kid` must be the absolute URL of a verification method: the document's
/// DID, `#`, and a fragment. The ones this crate issues end in the key's
/// thumbprint URI, `did:web:…#urn:ietf:params:oauth:jwk-thumbprint:sha-256:…`.
/// There is no fallback to a default key: a token that does not say which key
/// signed it is not verified against one chosen for it. `None` unless **all** of
/// these hold:
///
/// - the `kid` without its fragment is the document's own `id`, and a
///   verification method whose absolute `id` is the `kid` has that same
///   `controller`. These are the binding checks of the Controlled Identifiers
///   v1.0 retrieval algorithm (§3.3): a document vouches only for its own keys;
/// - `assertionMethod` references that method;
/// - it gives its key once, as a `publicKeyJwk` or as a `publicKeyMultibase`. Controlled
///   Identifiers v1.0 §2.2.1 forbids both in one method, and two readers could take two
///   different keys from it;
/// - that key is an Ed25519 key (`OKP`, `crv: Ed25519`) or an EC key on
///   P-256, P-384 or P-521 (`EC`, `crv` naming that curve), on its curve. A
///   `publicKeyMultibase` is read by [`PublicKey::from_multikey`];
/// - if the fragment is a thumbprint URI, it is that key's own. An identifier
///   that claims to be derived from the key is held to it, or a document could
///   file any key under another key's name. Other fragments, such as `#key-1`
///   in a document someone else wrote, are taken as the names they are;
/// - if the JWK declares an `alg`, the JWS `alg` is the same string. A key that
///   says what it is for is held to it;
/// - if the JWK has a `use` or `key_ops`, it is one that verifies signatures
///   ([`PublicKey::from_jwk`]);
/// - the JWS `alg` names the key's algorithm (`EdDSA` or `Ed25519` for an Ed25519
///   key, `ES256`, `ES384` or `ES512` for a P-256, P-384 or P-521 key), even when the
///   JWK declares no `alg`.
///
/// The ids this crate issues are stable across rotation and revocation, so a
/// signature made before a rotation resolves to the key that made it. A revoked
/// key is absent from the document, and so resolves to nothing.
pub fn resolve_verification_key(did_document: &serde_json::Value, jws: &str) -> Option<PublicKey> {
    let header_b64 = protected_segment(jws)?;
    let UniqueObject(header) = decode_protected_header(&header_b64)?;
    let kid = header.get("kid")?.as_str()?;
    let jws_alg = header.get("alg")?.as_str()?;

    let (document_url, fragment) = kid.split_once('#')?;
    let document_id = did_document.get("id")?.as_str()?;
    if fragment.is_empty() || document_url != document_id {
        return None;
    }

    let vm = did_document["verificationMethod"]
        .as_array()?
        .iter()
        .find(|vm| {
            vm.get("id")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|id| absolute(document_id, id) == kid)
        })?;
    if vm.get("controller").and_then(serde_json::Value::as_str) != Some(document_id)
        || !is_assertion_method(did_document, document_id, kid)
    {
        return None;
    }

    let jwk = vm.get("publicKeyJwk");
    let key = match (jwk, vm.get("publicKeyMultibase")) {
        (Some(jwk), None) => PublicKey::from_jwk(jwk)?,
        (None, Some(multikey)) => PublicKey::from_multikey(multikey.as_str()?)?,
        _ => return None,
    };

    if fragment.starts_with(JWK_THUMBPRINT_URI_PREFIX) && fragment != key.thumbprint_uri() {
        return None;
    }
    if let Some(declared) = jwk.and_then(|jwk| jwk.get("alg"))
        && declared.as_str() != Some(jws_alg)
    {
        return None;
    }
    // A JWK that declares no `alg` still has one: its key type's. The header is
    // checked against it again by `verify_jws`; refusing here as well keeps a
    // resolver caller from acting on a key the token's `alg` contradicts.
    if KeyAlgorithm::from_jose_alg(jws_alg) != Some(key.algorithm()) {
        return None;
    }
    Some(key)
}
