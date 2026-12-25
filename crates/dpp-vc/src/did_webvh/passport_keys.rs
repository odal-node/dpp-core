//! The keys for passports: those a document lists, and those the next one will.

use dpp_crypto::jws::PublicKey;
use dpp_crypto::keystore::{KeyBackend, PublicKeyInfo};
use serde_json::{Map, Value, json};

use super::history::exchanged;
use super::{DidWebvhVersion, DidWebvhWriteError};
use crate::did_builder::document_of;

/// The members of a document that this module writes.
const OWN_MEMBERS: [&str; 6] = [
    "@context",
    "id",
    "verificationMethod",
    "assertionMethod",
    "authentication",
    "alsoKnownAs",
];

/// The keys a key backend has under one id, all of them read at one moment.
pub(super) struct PassportKeys {
    current: PublicKeyInfo,
    archived: Vec<PublicKeyInfo>,
}

impl PassportKeys {
    pub(super) fn read(store: &dyn KeyBackend, key_id: &str) -> Result<Self, DidWebvhWriteError> {
        let keys = store.public_keys(key_id);
        let missing = || DidWebvhWriteError::DocumentKeys(format!("no key found for {key_id}"));
        let (current, archived) = keys.ok_or_else(missing)?;
        Ok(Self { current, archived })
    }

    /// The document that lists these keys under `did`, and no others.
    pub(super) fn document(&self, did: &str) -> Result<Value, DidWebvhWriteError> {
        let document = document_of(did.to_owned(), &self.current, &self.archived);
        document.map_err(|e| DidWebvhWriteError::DocumentKeys(e.to_string()))
    }

    /// Whether the backend has `key`: `Some(true)` as a revoked one.
    pub(super) fn revoked(&self, key: &PublicKey) -> Option<bool> {
        let mut records = std::iter::once(&self.current).chain(&self.archived);
        let record = records.find(|record| record.public_key().ok().as_ref() == Some(key));
        record.map(|record| record.revoked)
    }

    /// The document under `did` that follows the one in `last`.
    ///
    /// It lists the keys of the backend, and every key `last` lists unless the backend has it
    /// revoked or it is in `withdrawn`. So a key is not lost with the backend that held it.
    pub(super) fn document_after(
        &self,
        last: &DidWebvhVersion,
        did: &str,
        withdrawn: &[PublicKey],
    ) -> Result<Value, DidWebvhWriteError> {
        refuse_unknown_members(&last.document)?;
        let can_withdraw =
            |key: &PublicKey| lists(&last.document, key) && self.revoked(key) != Some(false);
        if !withdrawn.iter().all(can_withdraw) {
            return Err(DidWebvhWriteError::CannotWithdraw);
        }
        let old = exchanged(&last.document, last.did(), did);
        let mut document = self.document(did)?;

        let (mut methods, mut signers) = (
            items(&document, "verificationMethod").to_vec(),
            items(&document, "assertionMethod").to_vec(),
        );
        let is_signer = |id: &Value| {
            let signers = items(&old, "assertionMethod").iter();
            let mut signers = signers.map(|signer| absolute(signer, did));
            signers.any(|signer| signer == absolute(id, did))
        };
        for method in items(&old, "verificationMethod") {
            let key = key_in(method);
            let is_gone =
                |key: &PublicKey| withdrawn.contains(key) || self.revoked(key) == Some(true);
            if key.as_ref().is_some_and(is_gone) {
                continue;
            }
            // The method as it was, which can say more about the key than this module writes.
            match methods.iter_mut().find(|own| own["id"] == method["id"]) {
                Some(own) if key == key_in(own) => *own = method.clone(),
                Some(_) => {}
                None => {
                    if is_signer(&method["id"]) {
                        signers.push(method["id"].clone());
                    }
                    methods.push(method.clone());
                }
            }
        }
        for (name, list) in [
            ("verificationMethod", methods),
            ("assertionMethod", signers),
        ] {
            if !list.is_empty() {
                document[name] = Value::Array(list);
            }
        }

        // What another program wrote about a method can need its own context.
        if let Some(contexts) = document["@context"].as_array_mut() {
            for context in items(&old, "@context") {
                if !contexts.contains(context) {
                    contexts.push(context.clone());
                }
            }
        }

        // Every address it had, and not the one it has.
        let mut aliases = items(&last.document, "alsoKnownAs").to_vec();
        aliases.push(json!(last.did()));
        aliases.retain(|alias| alias != did);
        if !aliases.is_empty() {
            document["alsoKnownAs"] = Value::Array(aliases);
        }
        Ok(document)
    }
}

/// Refuse a document with something in it that the next one would not have.
fn refuse_unknown_members(document: &Value) -> Result<(), DidWebvhWriteError> {
    let mut members = document.as_object().into_iter().flat_map(Map::keys);
    if let Some(name) = members.find(|name| !OWN_MEMBERS.contains(&name.as_str())) {
        return Err(DidWebvhWriteError::UnknownMember(name.clone()));
    }
    for name in ["assertionMethod", "authentication"] {
        // A method can stand in one of these lists itself, and for this use alone.
        if items(document, name).iter().any(|item| !item.is_string()) {
            return Err(DidWebvhWriteError::UnknownMember(name.to_owned()));
        }
    }
    Ok(())
}

/// Whether `document` lists `key`, whatever it may be used for.
pub(super) fn lists(document: &Value, key: &PublicKey) -> bool {
    let methods = items(document, "verificationMethod").iter();
    methods.filter_map(key_in).any(|listed| listed == *key)
}

fn key_in(method: &Value) -> Option<PublicKey> {
    match method.get("publicKeyMultibase") {
        Some(multikey) => PublicKey::from_multikey(multikey.as_str()?),
        None => PublicKey::from_jwk(method.get("publicKeyJwk")?),
    }
}

fn items<'a>(document: &'a Value, name: &str) -> &'a [Value] {
    document[name].as_array().map_or(&[], Vec::as_slice)
}

/// An identifier with the DID in front, which may be left out in a document.
fn absolute(id: &Value, did: &str) -> String {
    let id = id.as_str().unwrap_or_default();
    if id.starts_with('#') {
        format!("{did}{id}")
    } else {
        id.to_owned()
    }
}
