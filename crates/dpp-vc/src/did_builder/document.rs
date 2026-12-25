//! Building a did:web identifier and its DID document.

use serde_json::{Map, Value, json};

use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::KeyBackend;

/// The DID of the issuer whose documents are served from `base_url`.
///
/// `did:web:{hostname}`, pathless, so it resolves to `/.well-known/did.json`. Only
/// the URL's authority is used: a trailing slash, path, query or fragment would
/// otherwise land inside the DID, where `/`, `?` and `#` begin a DID URL's own
/// components rather than belonging to the identifier. A user name and password
/// before the host are left out too: the DID is published. A port's colon is
/// percent-encoded, because it would otherwise read as a path separator.
pub fn did_for(base_url: &str) -> String {
    let is_scheme = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
    };
    let rest = match base_url.split_once("://") {
        Some((scheme, rest)) if is_scheme(scheme) => rest,
        _ => base_url,
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    format!("did:web:{}", host.replace(':', "%3A"))
}

/// Build a `did:web` DID document for an issuer.
///
/// The primary (current) key is listed first. Any archived keys that have not
/// been revoked are appended as secondary verification methods so that
/// signatures produced with rotated keys remain verifiable. Every method is
/// listed in `assertionMethod`; only the primary is in `authentication`.
///
/// This function only reads from `store`. Callers must provision the issuer's
/// key during application startup before serving this document, and only when
/// `store.has_key(key_id)` is false: `generate_key` replaces an existing key
/// without archiving it.
///
/// **A revoked key is never listed, the current one included**, so the document
/// publishes the same keys as [`build_issuer_metadata`]. A store's own calls never
/// leave its current key revoked, but a store whose file says so opens: one written
/// before key stores carried an integrity tag, sealed by
/// [`KeyStore::open_and_migrate`](dpp_crypto::keystore::KeyStore::open_and_migrate). Such a key signs nothing either
/// ([`KeyRevoked`](dpp_crypto::keystore::KeyRevoked)).
///
/// With no usable current key, `authentication` is left out rather than empty: DID Core
/// 1.0 §5.3.1 says that if it is present, "the associated value MUST be a set of
/// one or more verification methods", and §5.3.2 says the same of `assertionMethod`.
/// If the current key is missing, this function returns an error. When the current
/// key and all archived keys are revoked, `verificationMethod` and `assertionMethod`
/// are left out, and the document holds its `@context` and `id` alone.
///
/// [`build_issuer_metadata`]: crate::sd_jwt_vc::build_issuer_metadata
pub fn build_did_document(
    store: &dyn KeyBackend,
    base_url: &str,
    key_id: &str,
) -> anyhow::Result<Value> {
    // Only the public key is needed to build a DID document — read it
    // directly from the store's plaintext `verifying_key_hex` rather than
    // decrypting the private signing key just to derive it back.
    let (current, archived) = store
        .public_keys(key_id)
        .ok_or_else(|| anyhow::anyhow!("no key found for {key_id}"))?;
    let archived = archived.iter().filter(|key| !key.revoked);
    let archived = archived.map(|key| key.public_key());
    let archived = archived.collect::<anyhow::Result<Vec<_>>>()?;
    let current = (!current.revoked).then(|| current.public_key());
    let current = current.transpose()?;
    Ok(document_of(&did_for(base_url), current.as_ref(), &archived))
}

/// The document [`build_did_document`] describes, for a DID of any method that has one, and
/// the keys that are not revoked.
pub(crate) fn document_of(did: &str, current: Option<&PublicKey>, archived: &[PublicKey]) -> Value {
    let methods = current.into_iter().chain(archived);
    let verification_methods: Vec<Value> =
        methods.map(|key| verification_method(did, key)).collect();

    let mut doc = Map::new();
    doc.insert(
        "@context".to_owned(),
        json!([
            "https://www.w3.org/ns/did/v1",
            "https://www.w3.org/ns/cid/v1"
        ]),
    );
    doc.insert("id".to_owned(), Value::String(did.to_owned()));
    if let Some(primary) = current {
        let primary = verification_method(did, primary)["id"].clone();
        doc.insert("authentication".to_owned(), json!([primary]));
    }
    if !verification_methods.is_empty() {
        let assertion_methods: Vec<Value> = verification_methods
            .iter()
            .map(|vm| vm["id"].clone())
            .collect();
        doc.insert(
            "assertionMethod".to_owned(),
            Value::Array(assertion_methods),
        );
        doc.insert(
            "verificationMethod".to_owned(),
            Value::Array(verification_methods),
        );
    }

    Value::Object(doc)
}

/// One verification method: a `JsonWebKey` identified by its own thumbprint.
fn verification_method(did: &str, public_key: &PublicKey) -> Value {
    json!({
        "id": format!("{did}#{}", public_key.thumbprint_uri()),
        "type": "JsonWebKey",
        "controller": did,
        // The JWK shape comes from the algorithm recorded on the key, not from
        // an assumption here — `kty` and the parameter set differ per
        // algorithm, and `dpp-crypto` is the crate that knows which is which.
        // Per key, so a rotation across algorithms produces a document carrying
        // both shapes rather than one mislabelled.
        "publicKeyJwk": public_key.published_jwk()
    })
}
