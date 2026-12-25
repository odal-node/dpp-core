//! Writes `did:webvh` logs, valid or wrong in one chosen way.

use base64::Engine;
use chrono::{DateTime, Utc};
use dpp_crypto::jws::canonicalize;
use dpp_crypto::keystore::KeyEntry;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::super::{DidWebvhError, DidWebvhHistory};

/// The key called `name`, the same one every time.
pub(super) fn key(name: &str) -> KeyEntry {
    let secret: [u8; 32] = Sha256::digest(name).into();
    let public = ed25519_dalek::SigningKey::from_bytes(&secret).verifying_key();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    KeyEntry::from_private_jwk(&json!({
        "kty": "OKP",
        "crv": "Ed25519",
        "x": b64.encode(public.as_bytes()),
        "d": b64.encode(secret),
    }))
    .expect("an Ed25519 key")
}

pub(super) fn multikey(name: &str) -> String {
    key(name).public_key().multikey()
}

/// The base58btc of a SHA-256 multihash, written apart from the code under test.
pub(super) fn multihash(bytes: &[u8]) -> String {
    let mut hash = vec![0x12, 0x20];
    hash.extend(Sha256::digest(bytes));
    bs58::encode(hash).into_string()
}

fn canonical(value: &Value) -> Vec<u8> {
    canonicalize(value).expect("canonical JSON")
}

/// A document of `did` that lists the key called `name` as `#name`.
pub(super) fn document(did: &str, name: &str) -> Value {
    let id = format!("{did}#{name}");
    json!({
        "id": did,
        "verificationMethod": [{
            "id": id,
            "type": "Multikey",
            "controller": did,
            "publicKeyMultibase": multikey(name),
        }],
        "assertionMethod": [id],
    })
}

/// What goes into an entry, before it is hashed and signed.
pub(super) struct Draft {
    pub number: usize,
    /// The `versionId` of the entry before, or the code.
    pub before: String,
    pub time: String,
    pub parameters: Value,
    pub document: Value,
    pub signer: &'static str,
}

impl Draft {
    /// The finished entry. Its hash and signature are right, whatever its content.
    fn finish(self) -> Value {
        let mut entry = json!({
            "versionId": self.before,
            "versionTime": self.time,
            "parameters": self.parameters,
            "state": self.document,
        });
        let hash = multihash(&canonical(&entry));
        entry["versionId"] = json!(format!("{}-{hash}", self.number));
        entry["proof"] = json!([proof(&entry, self.signer, "eddsa-jcs-2022")]);
        entry
    }
}

/// A proof over `unsigned` by the key called `signer`.
pub(super) fn proof(unsigned: &Value, signer: &str, cryptosuite: &str) -> Value {
    let name = multikey(signer);
    let mut proof = json!({
        "type": "DataIntegrityProof",
        "cryptosuite": cryptosuite,
        "proofPurpose": "assertionMethod",
        "verificationMethod": format!("did:key:{name}#{name}"),
        "created": "2024-03-01T12:00:00Z",
    });
    let mut signed = Sha256::digest(canonical(&proof)).to_vec();
    signed.extend(Sha256::digest(canonical(unsigned)));
    let signature = key(signer).sign(&signed).expect("a signature");
    proof["proofValue"] = json!(format!("z{}", bs58::encode(signature).into_string()));
    proof
}

/// A log under construction. Changes are signed by the key called `update`.
pub(super) struct Log {
    pub did: String,
    pub entries: Vec<Value>,
}

impl Log {
    /// A log with one entry, at `acme.example` and with a passport key called `first`.
    pub(super) fn start() -> Self {
        Self::start_with(|_| {})
    }

    pub(super) fn start_with(change: impl FnOnce(&mut Draft)) -> Self {
        let mut draft = Draft {
            number: 1,
            before: "{SCID}".to_owned(),
            time: "2024-03-01T12:00:00Z".to_owned(),
            parameters: json!({
                "method": "did:webvh:1.0",
                "scid": "{SCID}",
                "updateKeys": [multikey("update")],
                "portable": true,
            }),
            document: document("did:webvh:{SCID}:acme.example", "first"),
            signer: "update",
        };
        change(&mut draft);
        let scid = multihash(&canonical(&json!({
            "versionId": "{SCID}",
            "versionTime": draft.time,
            "parameters": draft.parameters,
            "state": draft.document,
        })));
        let named = |value: &Value| -> Value {
            serde_json::from_str(&value.to_string().replace("{SCID}", &scid)).expect("JSON")
        };
        draft.before = draft.before.replace("{SCID}", &scid);
        draft.parameters = named(&draft.parameters);
        draft.document = named(&draft.document);
        Self {
            did: format!("did:webvh:{scid}:acme.example"),
            entries: vec![draft.finish()],
        }
    }

    /// The log with one more entry: some time later, nothing changed but what `change` does.
    pub(super) fn then(mut self, change: impl FnOnce(&mut Draft)) -> Self {
        let last = self.entries.last().expect("an entry");
        let number = self.entries.len() + 1;
        let mut draft = Draft {
            number,
            before: last["versionId"].as_str().expect("text").to_owned(),
            time: format!("2025-{number:02}-01T12:00:00Z"),
            parameters: json!({}),
            document: last["state"].clone(),
            signer: "update",
        };
        change(&mut draft);
        self.entries.push(draft.finish());
        self
    }

    /// The same DID at `host`, moved there in the way the method asks for.
    pub(super) fn moved_to(self, host: &str) -> Self {
        let old = self.entries.last().expect("an entry")["state"]["id"].clone();
        let new = format!("{}:{host}", self.did.rsplit_once(':').expect("a DID").0);
        self.then(|draft| {
            draft.document = document(&new, "first");
            draft.document["alsoKnownAs"] = json!([old]);
        })
    }

    pub(super) fn text(&self) -> String {
        let lines = self.entries.iter().map(|entry| format!("{entry}\n"));
        lines.collect()
    }

    pub(super) fn read(&self) -> Result<DidWebvhHistory, DidWebvhError> {
        DidWebvhHistory::read(&self.did, &self.text(), now())
    }
}

/// The reader's clock.
pub(super) fn now() -> DateTime<Utc> {
    "2026-12-24T12:00:00Z".parse().expect("a time")
}
