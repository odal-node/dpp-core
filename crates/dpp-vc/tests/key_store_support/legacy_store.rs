//! A key store file whose current key is revoked, in the format key stores had
//! before they carried an integrity tag.
//!
//! A store's own calls never leave its current key revoked, and a store written
//! today seals the flag under its integrity tag. A store written before the tag
//! existed carries the flag in plaintext, and `KeyStore::open_and_migrate` opens it,
//! re-encrypts it and seals it as it finds it. That is how a revoked current key
//! reaches the document builders, so it is how the tests here make one.
//!
//! The file is the oldest format `open_and_migrate` reads: `kdf`, `salt` and a map from
//! key name to record, each private key encrypted with AES-256-GCM under a key that
//! Argon2id derives from the passphrase, with no associated data. The Ed25519 keys are
//! generated when the store is written and are not kept, so no key material is committed.

use std::path::PathBuf;
use std::sync::LazyLock;

use aes_gcm::aead::{Aead, KeyInit, consts::U12};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::Argon2;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::SigningKey;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// The passphrase every store here is written under, new at each run.
pub static PASSPHRASE: LazyLock<String> = LazyLock::new(|| uuid::Uuid::now_v7().to_string());

/// An Ed25519 key pair made for one store and thrown away with it.
struct TestKey {
    secret: [u8; 32],
    public: [u8; 32],
}

impl TestKey {
    fn generate() -> Self {
        let key = SigningKey::generate(&mut rand::rand_core::UnwrapErr(rand::rngs::SysRng));
        Self {
            secret: key.to_bytes(),
            public: key.verifying_key().to_bytes(),
        }
    }
}

/// The cipher a store under [`PASSPHRASE`] and `salt` encrypts its keys with. Argon2's
/// defaults are the parameters the key store uses.
fn cipher(salt: &[u8]) -> Aes256Gcm {
    let mut key = Key::<Aes256Gcm>::default();
    Argon2::default()
        .hash_password_into(PASSPHRASE.as_bytes(), salt, &mut key)
        .expect("derive the key");
    Aes256Gcm::new(&key)
}

/// One record: `key`'s private half encrypted under `cipher`, its public half and
/// fingerprint in plaintext beside it, and `revoked` as given.
fn record(cipher: &Aes256Gcm, key: &TestKey, revoked: bool) -> Value {
    let nonce: [u8; 12] = rand::random();
    let encrypted = cipher
        .encrypt(<&Nonce<U12>>::from(&nonce), key.secret.as_slice())
        .expect("encrypt the private key");

    json!({
        "encrypted_signing_key": encrypted,
        "nonce": nonce.to_vec(),
        "fingerprint": hex::encode(Sha256::digest(key.public)),
        "verifying_key_hex": hex::encode(key.public),
        "revoked": revoked,
        "algorithm": "EdDSA",
    })
}

/// Write a store at a fresh temporary path whose current key under `key_id` is revoked,
/// beside an archived key that is not when `with_archived` is set, and return the
/// path. Both keys are generated here, one pair per call. Open it with
/// `KeyStore::open_and_migrate` and [`PASSPHRASE`].
pub fn with_revoked_current(label: &str, key_id: &str, with_archived: bool) -> PathBuf {
    let salt: [u8; 16] = rand::random();
    let cipher = cipher(&salt);
    let mut records = Map::new();
    records.insert(
        key_id.to_owned(),
        record(&cipher, &TestKey::generate(), true),
    );
    if with_archived {
        records.insert(
            format!("{key_id}#archived-0"),
            record(&cipher, &TestKey::generate(), false),
        );
    }

    let file = json!({ "kdf": "argon2id", "salt": STANDARD.encode(salt), "keys": records });
    let path = std::env::temp_dir().join(format!("test-{label}-{}.json", uuid::Uuid::now_v7()));
    std::fs::write(&path, file.to_string()).expect("write the key store");
    path
}
