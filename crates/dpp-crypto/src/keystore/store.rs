//! [`KeyStore`] — the encrypted on-disk record map, and its persistence envelope.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload, consts::U12},
};
use anyhow::{Context, Result};
use rand::Rng;
use zeroize::Zeroizing;

use super::crypto::{
    compute_envelope_hmac, derive_aes_key_argon2, derive_aes_key_sha256, derive_integrity_key,
    verify_envelope_hmac,
};
use super::entry::{KeyEntry, SigningMaterial, fingerprint_of};
use super::error::{KeyStoreMissing, KeyStoreTooNew};
use super::lock::StoreLock;
use super::revocation::RevocationRegistry;
use super::rotation::{ARCHIVE_MARKER, check_key_id};
use crate::jws::algorithm::KeyAlgorithm;
use crate::jws::public_key::PublicKey;

/// Type alias for the key-ID → record map stored in the key store.
pub(crate) type KeyRecordMap = HashMap<String, KeyRecord>;

/// Salt length for Argon2id key derivation (16 bytes = 128 bits).
const ARGON2_SALT_LEN: usize = 16;

/// The store format this build writes.
///
/// V1 was a bare record map under a SHA-256-derived key. V2 added `kdf`/`salt`
/// (Argon2id). V3 added the envelope `hmac`. **V4 binds each record's ciphertext
/// to its own fingerprint** via AES-GCM associated data — see
/// [`KeyStore::record_aad`].
///
/// Absent from a file means pre-V4. A higher number is a file of a later release, which
/// [`refuse_later_format`] refuses.
///
/// Raise it with every change of what a file holds, an added member included: the number is
/// all an older build has to know a newer file by.
///
/// The integrity tag does not cover it. Nothing can be weakened through it today: a file
/// with a lower number is refused, or its records do not decrypt. **The next format puts it
/// under the tag** ([`compute_envelope_hmac`]). That is not a change to make by itself,
/// because every file would be migrated and no earlier release could open one again.
const STORE_VERSION: u32 = 4;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeyRecord {
    pub(crate) encrypted_signing_key: Vec<u8>,
    pub(crate) nonce: Vec<u8>,
    pub(crate) fingerprint: String,
    pub(crate) verifying_key_hex: String,
    /// True once the key has been revoked (e.g. on compromise). Revoked keys are
    /// excluded from the published DID document, so signatures they produced no
    /// longer verify. Defaults to false (back-compat with pre-revocation stores).
    #[serde(default)]
    pub(crate) revoked: bool,
    /// The signature algorithm this key pair uses. Serialises as its JOSE
    /// identifier (`"EdDSA"`), so the on-disk shape is unchanged. Defaults for
    /// back-compat with pre-algorithm-agility stores; an *unrecognised*
    /// algorithm fails to deserialise rather than loading a key nothing can
    /// safely use.
    #[serde(default = "default_algorithm")]
    pub(crate) algorithm: KeyAlgorithm,
}

impl KeyRecord {
    /// Construct a fresh, non-revoked record for a newly generated key pair.
    pub(crate) fn new(
        encrypted_signing_key: Vec<u8>,
        nonce: Vec<u8>,
        fingerprint: String,
        verifying_key_hex: String,
        algorithm: KeyAlgorithm,
    ) -> Self {
        Self {
            encrypted_signing_key,
            nonce,
            fingerprint,
            verifying_key_hex,
            revoked: false,
            algorithm,
        }
    }
}

pub(crate) fn default_algorithm() -> KeyAlgorithm {
    KeyAlgorithm::Ed25519
}

/// A key's public half plus its revocation state, read directly from the
/// stored record's plaintext `verifying_key_hex`/`revoked` fields — no
/// private-key decryption involved. For callers (like the `did:web` document
/// builder in `dpp-vc`) that only ever need the public key, this avoids an
/// AES-GCM decrypt per key on every call.
///
/// `algorithm` travels with the key because a reader cannot otherwise know how
/// to represent it: the DID-document builder needs it to choose the JWK shape,
/// and guessing is how a key ends up published under the wrong `kty`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PublicKeyInfo {
    pub verifying_key_hex: String,
    pub revoked: bool,
    pub algorithm: KeyAlgorithm,
}

impl From<&KeyRecord> for PublicKeyInfo {
    fn from(record: &KeyRecord) -> Self {
        Self {
            verifying_key_hex: record.verifying_key_hex.clone(),
            revoked: record.revoked,
            algorithm: record.algorithm,
        }
    }
}

impl PublicKeyInfo {
    /// The public half of a key and its revocation state, for a
    /// [`KeyBackend`](super::KeyBackend) to answer
    /// [`public_key`](super::KeyBackend::public_key) with.
    #[must_use]
    pub fn new(public_key: &PublicKey, revoked: bool) -> Self {
        Self {
            verifying_key_hex: hex::encode(public_key.as_bytes()),
            revoked,
            algorithm: public_key.algorithm(),
        }
    }

    /// The recorded public key, validated as a key of the recorded algorithm.
    ///
    /// # Errors
    /// If the recorded public key is not hexadecimal, or not a key of its
    /// algorithm.
    pub fn public_key(&self) -> Result<PublicKey> {
        let bytes = hex::decode(&self.verifying_key_hex)
            .context("the recorded public key is not valid hexadecimal")?;
        PublicKey::from_bytes(self.algorithm, &bytes).context("the recorded public key")
    }

    /// The key's RFC 9278 thumbprint URI.
    ///
    /// This is the key's identity on the wire: it is the fragment of the
    /// verification method's identifier in the DID document, the `kid` of the
    /// published JWK, and the `kid` of an SD-JWT VC. It is derived from the
    /// public key alone, so it does not change when the key is rotated out or
    /// revoked.
    ///
    /// # Errors
    /// If the recorded public key is not valid hexadecimal.
    pub fn thumbprint_uri(&self) -> Result<String> {
        Ok(self.public_key()?.thumbprint_uri())
    }
}

/// On-disk envelope for the key store file.
///
/// V2 adds `kdf` and `salt` fields. If `kdf` is missing (V1 format), the
/// store was encrypted with bare SHA-256: [`KeyStore::open`] refuses it and
/// [`KeyStore::open_and_migrate`] upgrades it to Argon2id.
///
/// V3 adds `hmac` — an HMAC-SHA256 over the serialised `keys` map, keyed
/// with a 32-byte integrity key derived separately from the passphrase.
/// This detects file tampering (swapped keys, modified fingerprints, etc.).
#[derive(serde::Serialize, serde::Deserialize)]
struct StoreEnvelope {
    /// Store format version. Absent means pre-V4 — records are not bound to
    /// their fingerprints. See [`STORE_VERSION`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<u32>,
    /// KDF identifier. `"argon2id"` for V2+, absent for V1 (legacy SHA-256).
    #[serde(default)]
    kdf: Option<String>,
    /// Base64-encoded salt used by Argon2id. Absent for V1.
    #[serde(default)]
    salt: Option<String>,
    /// HMAC-SHA256 over the canonical JSON serialisation of `keys`, keyed
    /// with a passphrase-derived integrity key. Absent for V1/V2 stores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hmac: Option<String>,
    /// The key records themselves.
    keys: KeyRecordMap,
}

/// Why a store cannot be opened by [`KeyStore::open`] without being upgraded.
///
/// Each variant is a security property the store predates. They are reported
/// rather than silently accommodated: every one of them was previously accepted
/// on open, which meant a store could be *downgraded* into the weaker shape and
/// opened without complaint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeNeeded {
    /// Encrypted under the bare SHA-256 KDF — no salt, no iterations.
    LegacyKdf,
    /// No envelope HMAC, so the plaintext fields — including `revoked` — are
    /// unauthenticated and a record swap is undetectable.
    MissingIntegrityTag,
    /// Records are not bound to their fingerprints (pre-V4).
    UnboundRecords,
}

impl UpgradeNeeded {
    /// What is wrong, and what it costs.
    const fn describe(self) -> &'static str {
        match self {
            Self::LegacyKdf => "encrypted with the legacy SHA-256 KDF (no salt, no iterations)",
            Self::MissingIntegrityTag => {
                "carries no integrity tag, so its revocation flags and key IDs are unauthenticated"
            }
            Self::UnboundRecords => {
                "predates per-record binding, so a record's ciphertext is not tied to its own fingerprint"
            }
        }
    }
}

/// Thread-safe store that loads, encrypts, and caches Ed25519 signing keys.
///
/// Encryption key is derived from a passphrase using Argon2id with a random
/// 128-bit salt. A separate 32-byte integrity key (derived from the same
/// passphrase + salt with a different Argon2 context) is used to compute
/// an HMAC-SHA256 over the serialised key map, protecting against file
/// tampering. A store in an older format, including the bare SHA-256 one, is
/// refused by [`Self::open`] and upgraded in place by
/// [`Self::open_and_migrate`]; see [`UpgradeNeeded`]. Both open a store that exists and
/// refuse a path with no file as [`KeyStoreMissing`]; [`Self::create`] makes one.
///
/// # One handle per file
///
/// [`Self::create`], [`Self::open`] and [`Self::open_and_migrate`] take an exclusive lock on
/// `<store file>.lock`, beside the store, and hold it until the handle is dropped or
/// the process ends. A second open of the same file, from this process or another,
/// is refused at once with [`KeyStoreLocked`](super::KeyStoreLocked), which names the
/// lock file. Nothing waits or retries: a host whose restart overlaps the old
/// process opens the store again itself.
///
/// Every write replaces the file from this handle's in-memory map, and with one
/// handle that map is the file. So no write discards another handle's key, and a key
/// revoked through one handle cannot go on signing or being published through another.
/// The lock is on a file beside the store because each write renames a temp file over
/// the store, which would leave a lock on the old file guarding nothing. The lock
/// file is left in place when the handle is dropped, since removing it would race an
/// open, and it holds nothing.
///
/// The store file is resolved before it is locked, so a relative path, an absolute one,
/// a `..` and a symlink to the file are one store, and the handle reads and saves
/// through the resolved path: a save replaces the file a link points at, and not the
/// link. A store file cannot be named `*.lock`, which is the name of a lock file.
///
/// What this does not stop: a build older than the lock takes none, so it can open
/// the file beside a newer build and save over what the newer one wrote since. It
/// does refuse, on open, a file that holds a record of an algorithm it does not
/// know. Never run an older build against a file a newer one has open.
pub struct KeyStore {
    pub(crate) path: std::path::PathBuf,
    /// The revocation cells of the entries this store hands out. Taken after `records`
    /// and never before it. Dropped with the store, which closes the cells.
    ///
    /// Declared before `lock`, because fields drop in declaration order: the cells close
    /// before the lock is released, so no other handle can open the file and revoke a
    /// key while an entry of this store still signs.
    pub(crate) revocations: RevocationRegistry,
    /// The lock that makes this the only handle on the file. Held for as long as the
    /// handle is, and moved, not released, when `open_and_migrate` re-opens the file.
    pub(crate) lock: StoreLock,
    pub(crate) cipher: Aes256Gcm,
    /// 32-byte key used for HMAC-SHA256 file integrity checks.
    pub(crate) integrity_key: [u8; 32],
    pub(crate) salt: [u8; ARGON2_SALT_LEN],
    pub(crate) records: RwLock<KeyRecordMap>,
    /// True if the store was opened with a legacy SHA-256 derived key and
    /// needs re-encryption with Argon2id. Writes are refused until
    /// `migrate_if_needed` clears it.
    pub(crate) needs_migration: RwLock<bool>,
    /// Which security property this store predates, if any. `None` once it is
    /// at [`STORE_VERSION`] with an Argon2id key and a verified integrity tag.
    pub(crate) upgrade_needed: Option<UpgradeNeeded>,
    /// Whether this store's records are bound to their own fingerprints.
    ///
    /// Read on every decrypt: a pre-V4 record was encrypted with no associated
    /// data and will not open if we supply some.
    pub(crate) records_bound: bool,
}

impl KeyStore {
    /// Open a store, refusing one that predates any of the current security
    /// properties.
    ///
    /// # Why this refuses rather than accommodates
    ///
    /// Every legacy shape [`UpgradeNeeded`] names was previously accepted here
    /// silently: a store with `kdf` absent opened under the unsalted SHA-256
    /// KDF, and a store with no `hmac` opened with **no integrity check at
    /// all** — which left the plaintext `revoked` flag unauthenticated, and that
    /// flag is what `dpp-vc`'s `did:web` builder reads to drop a compromised key
    /// from the published DID document.
    ///
    /// Accepting a weaker shape on read means an attacker who can write the file
    /// can *choose* the weaker shape. The tolerance was for stores written by
    /// older versions of this crate, and refusing them here does not strand one:
    /// [`Self::open_and_migrate`] upgrades and opens them. What changes is that
    /// the weak path now requires a caller who asked for it by name.
    ///
    /// # Locking
    ///
    /// Takes the exclusive lock described under "One handle per file" on [`KeyStore`], and
    /// holds it until the handle is dropped. The lock is taken before the file is
    /// read, so what is read is what no other handle will change under it.
    ///
    /// # Errors
    ///
    /// [`KeyStoreLocked`](super::KeyStoreLocked) if another handle on the file is open,
    /// in this process or another. [`KeyStoreMissing`] if no file is at `path`: an open
    /// never makes a store, [`Self::create`] does. [`KeyStoreTooNew`] if a later release
    /// wrote the file. Names the specific property the store
    /// predates, and points at `open_and_migrate`.
    pub fn open(path: impl AsRef<Path>, passphrase: &str) -> Result<Self> {
        let lock = StoreLock::acquire(path.as_ref())?;
        Self::open_strictly(passphrase, lock)
    }

    /// Make a new, empty store at `path`, encrypted under `passphrase`, and write it.
    ///
    /// The file is written before this returns, so a store that was made exists from
    /// then on: [`Self::open`] reads it after a restart, even one that comes before any
    /// key was generated in it. The directory has to exist.
    ///
    /// Takes the exclusive lock [`Self::open`] takes, and holds it until the handle is
    /// dropped.
    ///
    /// # Errors
    ///
    /// [`KeyStoreLocked`](super::KeyStoreLocked) if another handle on the file is open,
    /// in this process or another. A path where anything already is, a store, another
    /// file or a symlink whose target is missing, is refused: making a store there would
    /// replace what is there, and every key a store held. That is asked when `create`
    /// starts and again when it commits, since the lock does not stop a process that writes
    /// the file directly. Otherwise the file could not be written.
    pub fn create(path: impl AsRef<Path>, passphrase: &str) -> Result<Self> {
        let lock = StoreLock::acquire(path.as_ref())?;
        let path = lock.store_path().to_owned();
        // `symlink_metadata`, so a symlink is refused whether or not its target exists:
        // a store saved over one replaces the link, and the store it pointed at, on a
        // volume not mounted yet, would no longer be the one this path names.
        match std::fs::symlink_metadata(&path) {
            Ok(_) => anyhow::bail!(
                "{} already exists: `create` makes a new store and never replaces what is \
                 there; open a store with `KeyStore::open`",
                path.display()
            ),
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                return Err(
                    anyhow::Error::new(e).context(format!("look for a file at {}", path.display()))
                );
            }
        }
        let store = Self::fresh(path, passphrase, lock)?;
        // Not `commit`, whose rename replaces whatever is at the path: the lock
        // stops other handles, not a process that writes the file directly, so the path
        // is claimed again at the commit, which fails if anything got there first.
        write_new(&store.path, &store.envelope_bytes(&KeyRecordMap::new())?)?;
        Ok(store)
    }

    /// [`Self::open`], under a lock that is already held, on the file the lock is for.
    /// A failure drops the lock.
    pub(crate) fn open_strictly(passphrase: &str, lock: StoreLock) -> Result<Self> {
        let path = lock.store_path().to_owned();
        let store = Self::read_store(path, passphrase, lock)?;
        if let Some(reason) = store.upgrade_needed {
            anyhow::bail!(
                "key store {}; open it with `KeyStore::open_and_migrate` to upgrade it in place",
                reason.describe()
            );
        }
        Ok(store)
    }

    /// Open a store whatever shape it is in, recording what it predates.
    ///
    /// `pub(crate)` — [`Self::open`] and [`Self::open_and_migrate`] are the two
    /// doors, and this is deliberately not a third.
    pub(crate) fn open_permissively(path: impl AsRef<Path>, passphrase: &str) -> Result<Self> {
        let lock = StoreLock::acquire(path.as_ref())?;
        let path = lock.store_path().to_owned();
        Self::read_store(path, passphrase, lock)
    }

    /// Read the store at `path`, holding `lock` on it. `path` is the one the lock settled
    /// on, and is what the handle reads and saves through. A path with no file is
    /// refused with [`KeyStoreMissing`]: reading never makes a store.
    fn read_store(path: impl AsRef<Path>, passphrase: &str, lock: StoreLock) -> Result<Self> {
        // `try_exists`, not `exists`: a file that cannot be looked at, for want of a
        // permission, is that error, and not a store that is missing.
        let exists = path
            .as_ref()
            .try_exists()
            .with_context(|| format!("look for the key store file {}", path.as_ref().display()))?;
        if exists {
            let bytes = std::fs::read(&path).context("Failed to read key store file")?;
            refuse_later_format(path.as_ref(), &bytes)?;

            // Try to deserialize as the V2/V3 envelope first. A legacy V0/V1
            // store is a raw `{ "key_id": KeyRecord }` map with no envelope
            // wrapper, so fall back to that shape if the envelope parse fails.
            let envelope: StoreEnvelope = match serde_json::from_slice(&bytes) {
                Ok(env) => env,
                Err(_) => {
                    let keys: KeyRecordMap = serde_json::from_slice(&bytes)
                        .context("Failed to deserialise key store")?;
                    StoreEnvelope {
                        version: None,
                        kdf: None,
                        salt: None,
                        hmac: None,
                        keys,
                    }
                }
            };
            let records_bound = envelope.version.unwrap_or(0) >= STORE_VERSION;

            if envelope.kdf.as_deref() == Some("argon2id") {
                // V2/V3 format — Argon2id.
                let salt_b64 = envelope.salt.as_deref().ok_or_else(|| {
                    anyhow::anyhow!("key store has kdf=argon2id but no salt field")
                })?;
                let salt_vec =
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, salt_b64)
                        .context("invalid base64 salt in key store")?;
                let salt: [u8; ARGON2_SALT_LEN] = salt_vec.as_slice().try_into().map_err(|_| {
                    anyhow::anyhow!(
                        "key store salt has wrong length: expected {ARGON2_SALT_LEN}, got {}",
                        salt_vec.len()
                    )
                })?;
                let cipher_key = derive_aes_key_argon2(passphrase, &salt)?;
                let cipher = Aes256Gcm::new(&cipher_key);
                let integrity_key = derive_integrity_key(passphrase, &salt)?;

                // A present HMAC is always verified, and a failure is fatal
                // regardless of which door was used: a tampered store is not a
                // store to be upgraded, it is one to be refused.
                //
                // An absent HMAC no longer opens quietly. It is recorded as an
                // upgrade requirement so `open` refuses it and
                // `open_and_migrate` repairs it — the plaintext `revoked` flag
                // is unauthenticated without it, and that flag decides whether a
                // compromised key stays in the published DID document.
                let mut upgrade_needed = None;
                if let Some(ref stored_hmac) = envelope.hmac {
                    verify_envelope_hmac(
                        &integrity_key,
                        "argon2id",
                        salt_b64,
                        &envelope.keys,
                        stored_hmac,
                    )?;
                    if !records_bound {
                        upgrade_needed = Some(UpgradeNeeded::UnboundRecords);
                    }
                } else if records_bound {
                    // Every current-format store is written with a tag, so a missing
                    // one is tampering. An upgrade must not authenticate revocation
                    // flags and public keys that were never checked.
                    anyhow::bail!(
                        "key store is in the current format but carries no integrity tag; \
                         refusing to open it"
                    );
                } else {
                    upgrade_needed = Some(UpgradeNeeded::MissingIntegrityTag);
                }

                Ok(Self {
                    path: path.as_ref().to_owned(),
                    lock,
                    cipher,
                    integrity_key,
                    salt,
                    records: RwLock::new(envelope.keys),
                    revocations: RevocationRegistry::closing(),
                    needs_migration: RwLock::new(false),
                    upgrade_needed,
                    records_bound,
                })
            } else {
                // V1 format — legacy SHA-256. Open with legacy KDF, flag for migration.
                tracing::warn!(
                    "key store at {:?} uses legacy SHA-256 KDF — `open_and_migrate` upgrades it to Argon2id",
                    path.as_ref()
                );

                // V1 files might be a raw HashMap (pre-envelope) or an
                // envelope with kdf=null. Try the envelope's `keys` first;
                // fall back to treating the whole file as the map.
                let records = if !envelope.keys.is_empty() {
                    envelope.keys
                } else {
                    // Raw V0/V1 format: file is just `{ "key_id": KeyRecord }`.
                    serde_json::from_slice(&bytes)
                        .context("Failed to deserialise legacy key store")?
                };

                let cipher_key = derive_aes_key_sha256(passphrase);
                let cipher = Aes256Gcm::new(&cipher_key);

                // Generate a new salt for the eventual migration.
                let mut salt = [0u8; ARGON2_SALT_LEN];
                crate::os_rng().fill_bytes(&mut salt);

                // Integrity key will be derived properly after migration.
                let integrity_key = derive_integrity_key(passphrase, &salt)?;

                Ok(Self {
                    path: path.as_ref().to_owned(),
                    lock,
                    cipher,
                    integrity_key,
                    salt,
                    records: RwLock::new(records),
                    revocations: RevocationRegistry::closing(),
                    needs_migration: RwLock::new(true),
                    upgrade_needed: Some(UpgradeNeeded::LegacyKdf),
                    // A legacy store predates binding by definition; migration
                    // re-encrypts every record and sets this.
                    records_bound: false,
                })
            }
        } else {
            Err(KeyStoreMissing {
                path: path.as_ref().to_owned(),
            }
            .into())
        }
    }

    /// A new, empty store for `path` under a fresh salt, holding `lock` on it. Writes
    /// nothing: [`Self::create`] saves it.
    fn fresh(path: PathBuf, passphrase: &str, lock: StoreLock) -> Result<Self> {
        let mut salt = [0u8; ARGON2_SALT_LEN];
        crate::os_rng().fill_bytes(&mut salt);
        let cipher_key = derive_aes_key_argon2(passphrase, &salt)?;
        let cipher = Aes256Gcm::new(&cipher_key);
        let integrity_key = derive_integrity_key(passphrase, &salt)?;

        Ok(Self {
            path,
            lock,
            cipher,
            integrity_key,
            salt,
            records: RwLock::new(HashMap::new()),
            revocations: RevocationRegistry::closing(),
            needs_migration: RwLock::new(false),
            upgrade_needed: None,
            // Nothing to migrate: every record this store will ever hold is
            // written by this build, bound.
            records_bound: true,
        })
    }

    /// Generate an Ed25519 key under `key_id`. See [`Self::generate_key_with`].
    pub fn generate_key(&self, key_id: &str) -> Result<KeyEntry> {
        self.generate_key_with(key_id, KeyAlgorithm::Ed25519)
    }

    /// Generate a key of `algorithm` under `key_id`, replacing any key there.
    ///
    /// The key it replaces is not archived, so the store no longer holds it, unless an
    /// earlier [`archive_key`](Self::archive_key) kept a copy. Every entry of a replaced key
    /// refuses to sign with [`KeyRemoved`](super::KeyRemoved), since no key set publishes
    /// it. To retire a key and keep it published, use [`rotate_key`](Self::rotate_key).
    ///
    /// # Errors
    /// When `key_id` contains `#archived-`, which is how a rotation names an archived
    /// key, when the store still needs migration, or when it cannot be written.
    pub fn generate_key_with(&self, key_id: &str, algorithm: KeyAlgorithm) -> Result<KeyEntry> {
        check_key_id(key_id)?;
        if *self.needs_migration.read().expect("lock") {
            anyhow::bail!(
                "key store requires KDF migration before writes are allowed — \
                 open it with `KeyStore::open_and_migrate`"
            );
        }
        let material = SigningMaterial::generate(algorithm);
        let (record, material) = self.seal_new_record(material)?;
        let fingerprint = record.fingerprint.clone();
        let mut map = self.records.write().expect("key store write lock poisoned");
        let mut proposed = map.clone();
        proposed.insert(key_id.to_owned(), record);
        self.commit(&mut map, proposed)?;
        Ok(self.new_entry(material, fingerprint))
    }

    /// Save `proposed`, make it the map the store holds, and bring the revocation cells in
    /// line with it. `map` is the records write guard, and it stays held throughout, so a
    /// `load_key` never sees a map that a cell has not caught up with. Every write goes
    /// through here.
    ///
    /// A save that fails before its rename has changed nothing, and `map` and every cell
    /// stay as they were. Once the rename has replaced the file, the file holds `proposed`,
    /// so the store takes it, even when the directory sync that follows fails. That error
    /// is returned after the install, and the next write starts from what the file holds
    /// rather than undoing it.
    ///
    /// On Unix the directory is synced after the rename, so a save that returns survives a
    /// crash: the rename changes the directory, and syncing the file does not make that
    /// change durable. Without it, a power loss could bring back the store as it was before
    /// the save, without a key the save added. See [`sync_dir_of`].
    pub(crate) fn commit(&self, map: &mut KeyRecordMap, proposed: KeyRecordMap) -> Result<()> {
        let bytes = self.envelope_bytes(&proposed)?;
        atomic_write(&self.path, &bytes).context("Failed to write key store file")?;
        *map = proposed;
        self.reconcile_revocations(map);
        sync_dir_of(&self.path).with_context(|| {
            format!(
                "the key store at {} was replaced, but its directory could not be synced, so \
                 a crash may bring back the store it replaced",
                self.path.display()
            )
        })
    }

    /// Reconcile the revocation cells with `map`: a key no record holds any more is
    /// removed, and one that every record holding it marks revoked is revoked.
    pub(crate) fn reconcile_revocations(&self, map: &KeyRecordMap) {
        self.revocations.reconcile(
            map.values()
                .map(|record| (record.fingerprint.as_str(), record.revoked)),
        );
    }

    /// The entry for key material this store has just installed under `fingerprint`. Made
    /// only after the record is in the map, so that a reconcile has seen it.
    pub(crate) fn new_entry(&self, material: SigningMaterial, fingerprint: String) -> KeyEntry {
        let revocation = self.revocations.cell(&fingerprint, false);
        KeyEntry::new(material, fingerprint, revocation)
    }

    /// Encrypt fresh key material into a record bound to its own fingerprint, and hand
    /// the material back beside it. Writes nothing, and makes no entry: an entry is made
    /// with [`Self::new_entry`] once the record is installed.
    pub(crate) fn seal_new_record(
        &self,
        material: SigningMaterial,
    ) -> Result<(KeyRecord, SigningMaterial)> {
        let public = material.public_key();
        let fingerprint = fingerprint_of(&public);
        let verifying_key_hex = hex::encode(public.as_bytes());

        let mut nonce_bytes = [0u8; 12];
        crate::os_rng().fill_bytes(&mut nonce_bytes);
        let nonce = <&Nonce<U12>>::from(&nonce_bytes);

        let secret = material.secret();
        let encrypted = self
            .cipher
            .encrypt(nonce, Self::record_payload(secret.as_ref(), &fingerprint))
            .map_err(|_| anyhow::anyhow!("AES-GCM encrypt failed"))?;
        drop(secret);

        let record = KeyRecord::new(
            encrypted,
            nonce_bytes.to_vec(),
            fingerprint.clone(),
            verifying_key_hex,
            material.algorithm(),
        );
        Ok((record, material))
    }

    /// Loads the current key under `key_id`.
    ///
    /// The entry signs only while this store still publishes its key. Once
    /// [`Self::revoke_and_rotate`] returns, every entry the store has handed out for the
    /// revoked key, this one included, refuses to sign at its next [`KeyEntry::sign`] with
    /// [`KeyRevoked`](super::KeyRevoked). If [`Self::generate_key_with`] replaces the key
    /// and no archive keeps it, the entry refuses with [`KeyRemoved`](super::KeyRemoved). A
    /// signature already under way when a change commits may finish. If the store is
    /// dropped, the entry refuses with [`KeyStoreClosed`](super::KeyStoreClosed), since the
    /// store's lock no longer stops another handle from revoking the key: open the store and
    /// load the key again.
    pub fn load_key(&self, key_id: &str) -> Result<KeyEntry> {
        let map = self.records.read().expect("key store read lock poisoned");
        let record = map
            .get(key_id)
            .ok_or_else(|| anyhow::anyhow!("no key found for {key_id}"))?;
        self.decrypt_record(record)
    }

    pub fn has_key(&self, key_id: &str) -> bool {
        let map = self.records.read().expect("key store read lock poisoned");
        map.contains_key(key_id)
    }

    /// The public key and revocation state of the current key under `key_id`,
    /// without decrypting the private key. Returns `None` if no such key exists.
    ///
    /// `pub` rather than `pub(crate)` because the `did:web` document builder
    /// lives in `dpp-vc` and needs exactly this: public key material and
    /// revocation state, never the private key.
    pub fn public_key(&self, key_id: &str) -> Option<PublicKeyInfo> {
        let map = self.records.read().expect("key store read lock poisoned");
        map.get(key_id).map(PublicKeyInfo::from)
    }

    /// Public keys of all archived records for `key_id`, in the same ascending
    /// timestamp order as [`Self::load_archived_keys`], without decrypting any
    /// private key material.
    pub fn archived_public_keys(&self, key_id: &str) -> Vec<PublicKeyInfo> {
        let map = self.records.read().expect("key store read lock poisoned");
        Self::archived_in(&map, key_id)
    }

    /// The current public key under `key_id` and the archived ones, from one read of the
    /// records, so that no rotation comes in between.
    pub(super) fn current_and_archived(
        &self,
        key_id: &str,
    ) -> Option<(PublicKeyInfo, Vec<PublicKeyInfo>)> {
        let map = self.records.read().expect("key store read lock poisoned");
        let current = map.get(key_id).map(PublicKeyInfo::from)?;
        Some((current, Self::archived_in(&map, key_id)))
    }

    fn archived_in(map: &HashMap<String, KeyRecord>, key_id: &str) -> Vec<PublicKeyInfo> {
        let prefix = format!("{key_id}{ARCHIVE_MARKER}");
        let mut entries: Vec<(&str, &KeyRecord)> = map
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k.as_str(), v))
            .collect();
        entries.sort_by_key(|(k, _)| *k);

        entries
            .into_iter()
            .map(|(_, record)| PublicKeyInfo::from(record))
            .collect()
    }

    /// Return all archived keys for the given identifier in ascending timestamp order.
    pub fn load_archived_keys(&self, key_id: &str) -> Vec<KeyEntry> {
        let prefix = format!("{key_id}{ARCHIVE_MARKER}");
        let map = self.records.read().expect("key store read lock poisoned");

        let mut entries: Vec<(&str, &KeyRecord)> = map
            .iter()
            .filter(|(k, _)| k.starts_with(&prefix))
            .map(|(k, v)| (k.as_str(), v))
            .collect();

        entries.sort_by_key(|(k, _)| *k);

        let mut result = Vec::with_capacity(entries.len());
        for (key_id, record) in entries {
            match self.decrypt_record(record) {
                Ok(entry) => result.push(entry),
                Err(e) => {
                    tracing::warn!(archive_key = key_id, error = %e, "failed to decrypt archived key — skipping");
                }
            }
        }
        result
    }

    /// The associated data binding a record's ciphertext to its own identity.
    ///
    /// The **fingerprint**, not the map key. `archive_key` and `rotate_inner`
    /// copy a record to a new map key *without re-encrypting it*, so associated
    /// data derived from the map key would make every archived key undecryptable
    /// the moment it was archived. The fingerprint is the SHA-256 of the public
    /// half: unique per key pair, stored in plaintext beside the ciphertext, and
    /// it travels with the record wherever it is filed.
    ///
    /// What this buys: a record's encrypted private key can no longer be moved
    /// onto a different record's plaintext. Swapping two records' ciphertexts —
    /// or grafting one onto a `verifying_key_hex` and `revoked` flag from
    /// another — now fails to decrypt instead of succeeding quietly.
    fn record_aad(fingerprint: &str) -> &[u8] {
        fingerprint.as_bytes()
    }

    /// An AES-GCM payload carrying `msg` bound to `fingerprint`.
    fn record_payload<'a>(msg: &'a [u8], fingerprint: &'a str) -> Payload<'a, 'a> {
        Payload {
            msg,
            aad: Self::record_aad(fingerprint),
        }
    }

    fn decrypt_record(&self, record: &KeyRecord) -> Result<KeyEntry> {
        let nonce = <&Nonce<U12>>::try_from(record.nonce.as_slice()).map_err(|_| {
            anyhow::anyhow!(
                "stored nonce is not 12 bytes ({} bytes) — corrupt or legacy key record",
                record.nonce.len()
            )
        })?;
        // A pre-V4 record was sealed with no associated data and will not open
        // if we supply any. `open` refuses such a store outright; this path is
        // reached only through `open_and_migrate`, which is re-encrypting them.
        let plaintext = if self.records_bound {
            self.cipher.decrypt(
                nonce,
                Self::record_payload(record.encrypted_signing_key.as_ref(), &record.fingerprint),
            )
        } else {
            self.cipher
                .decrypt(nonce, record.encrypted_signing_key.as_ref())
        };
        // `raw` is `Zeroizing`: the decrypted secret is cleared when it drops,
        // including on the early return below.
        let raw = Zeroizing::new(plaintext.map_err(|_| anyhow::anyhow!("AES-GCM decrypt failed"))?);

        // The record's algorithm decides how the secret is read. It is covered by
        // the envelope HMAC, so it cannot be flipped without failing open.
        let material = SigningMaterial::from_secret(record.algorithm, raw.as_slice())?;
        let revocation = self.revocations.cell(&record.fingerprint, record.revoked);
        Ok(KeyEntry::new(
            material,
            record.fingerprint.clone(),
            revocation,
        ))
    }

    /// The store file's bytes for `map`: the envelope, with its integrity tag.
    fn envelope_bytes(&self, map: &KeyRecordMap) -> Result<Vec<u8>> {
        let keys_clone: KeyRecordMap = map.clone();

        let salt_b64 =
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, self.salt);
        let hmac_hex =
            compute_envelope_hmac(&self.integrity_key, "argon2id", &salt_b64, &keys_clone)?;

        let envelope = StoreEnvelope {
            version: Some(STORE_VERSION),
            kdf: Some("argon2id".into()),
            salt: Some(salt_b64),
            hmac: Some(hmac_hex),
            keys: keys_clone,
        };
        serde_json::to_vec(&envelope).context("Failed to serialise key store")
    }
}

/// What a file says of its format, and nothing else of it.
///
/// The other members are skipped and not read. One that no value here can hold, such as a
/// number past `f64`, must not hide the version.
#[derive(serde::Deserialize)]
struct StatedFormat {
    version: Option<StatedVersion>,
}

/// In the oldest format, a bare map of records, `version` can only be the name of a key,
/// whose value is no number.
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum StatedVersion {
    Number(u64),
    Other(serde::de::IgnoredAny),
}

/// Refuse a file that states a later format than [`STORE_VERSION`].
///
/// Asked before the file is read as anything: a later format may have a shape this build
/// cannot read, and that would be reported as damage.
fn refuse_later_format(path: &Path, bytes: &[u8]) -> Result<(), KeyStoreTooNew> {
    let stated = serde_json::from_slice::<StatedFormat>(bytes)
        .ok()
        .and_then(|file| file.version);
    match stated {
        Some(StatedVersion::Number(found)) if found > u64::from(STORE_VERSION) => {
            Err(KeyStoreTooNew {
                path: path.to_owned(),
                found,
                supported: STORE_VERSION,
            })
        }
        _ => Ok(()),
    }
}

/// Write `bytes` to `path` atomically: write to a sibling temp file, fsync it,
/// then rename over the target. A crash mid-write therefore leaves the previous
/// key store intact rather than a half-written, integrity-failing file.
///
/// On Unix the temp file, and so the store it becomes, can be read and written by its
/// owner alone (`0600`). The records are encrypted, but a file other users can read is
/// one they can copy and attack the passphrase of offline, at their own pace. A store
/// written before keeps its mode until its next save. On other platforms the file takes
/// the permissions its directory gives.
///
/// The directory is not synced here: [`KeyStore::commit`] syncs it once it has taken the
/// map the file now holds, since an error from the sync comes after the file is replaced.
fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = write_temp(path, bytes)?;
    // `std::fs::rename` replaces an existing destination on both Unix and Windows.
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        anyhow::anyhow!("atomically replace key store: {e}")
    })
}

/// Write `bytes` to `path`, which must still be free: the creation-only counterpart of
/// [`atomic_write`], and what [`KeyStore::create`] commits with.
///
/// The temp file is written and synced as `atomic_write` writes it, then linked to `path`
/// with `std::fs::hard_link`, which fails when anything is at `path` by then. So a file
/// written there after `create` looked, by a process that takes no lock, is never
/// replaced, and a crash leaves either no store or a whole one. The temp name is removed
/// either way. It needs a file system with hard links; on one without, it fails and names
/// the error. On Unix the directory is then synced, as [`KeyStore::commit`] syncs it after
/// a save, so a store that `create` returns survives a crash.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = write_temp(path, bytes)?;
    let linked = std::fs::hard_link(&tmp, path);
    let _ = std::fs::remove_file(&tmp);
    linked.map_err(|e| {
        if e.kind() == ErrorKind::AlreadyExists {
            anyhow::anyhow!(
                "{} already exists: `create` makes a new store and never replaces what is \
                 there; open a store with `KeyStore::open`",
                path.display()
            )
        } else {
            anyhow::Error::new(e).context(format!(
                "link the new key store into place at {}",
                path.display()
            ))
        }
    })?;
    sync_dir_of(path).with_context(|| {
        format!(
            "the new key store at {} is written, but its directory could not be synced, so \
             a crash may lose it; open it with `KeyStore::open`",
            path.display()
        )
    })
}

/// Sync the directory `path` is in, so a name that a rename or link just wrote there
/// survives a crash. Syncing a file makes its contents durable, not the directory entry
/// that names it.
///
/// Unix only, where a directory opens as a file; on other platforms it does nothing. A
/// bare file name is in the current directory.
pub(crate) fn sync_dir_of(path: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if FAIL_DIR_SYNC.get() {
        return Err(std::io::Error::other(
            "a test made this directory sync fail",
        ));
    }
    #[cfg(unix)]
    {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        std::fs::File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// While set, every [`sync_dir_of`] on this thread fails. A failed sync comes after a
    /// rename has already replaced the store, which no file permission can stage for every
    /// user, root included.
    pub(crate) static FAIL_DIR_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Write `bytes` to a temp file beside `path`, synced, and return the temp file's path.
fn write_temp(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    use std::io::Write;

    let dir = path.parent().filter(|p| !p.as_os_str().is_empty());
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("keystore");
    let tmp_name = format!(".{file_name}.tmp.{}", std::process::id());
    let tmp = match dir {
        Some(d) => d.join(tmp_name),
        None => std::path::PathBuf::from(tmp_name),
    };

    let write_result = (|| -> Result<()> {
        let mut f = create_owner_only(&tmp).context("create temp key store")?;
        f.write_all(bytes).context("write temp key store")?;
        f.sync_all().context("fsync temp key store")?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(tmp)
}

/// Make `path` a new file, open for writing, with mode `0600` on Unix.
///
/// A temp file that a crashed save left is removed first. It is this handle's to remove,
/// since the store's lock makes it the one writer, and opening it in place would keep
/// whatever mode it was made with. `create_new` then refuses anything that appears at the
/// path in between, a symlink included, so a save never writes through a link into
/// another file.
fn create_owner_only(path: &Path) -> std::io::Result<std::fs::File> {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}
