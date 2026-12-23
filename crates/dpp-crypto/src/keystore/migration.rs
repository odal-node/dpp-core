use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, consts::U12},
};
use anyhow::{Context, Result};
use rand::Rng;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use super::crypto::derive_aes_key_argon2;
use super::store::{KeyRecord, KeyRecordMap, KeyStore};

impl KeyStore {
    /// Open the key store, run `migrate_if_needed` if it predates any current
    /// security property, and — if migration actually ran — re-open the file
    /// strictly so `self.cipher` reflects the new Argon2id key.
    ///
    /// This is the recommended entry point for production code, and the only
    /// public one that accepts a store [`UpgradeNeeded`](super::UpgradeNeeded)
    /// names: every store written before V4, Argon2id ones included. For a store
    /// already in the current format it is identical to a single `open` call.
    ///
    /// Locks the file as `open` does, and keeps the one lock through the upgrade and
    /// the re-open, so no other handle can open the file between them.
    ///
    /// # Errors
    ///
    /// [`KeyStoreLocked`](super::KeyStoreLocked) if another handle on the file is open,
    /// in this process or another, and [`KeyStoreMissing`](super::KeyStoreMissing) if no
    /// file is at `path`; otherwise as `open`, except that a store that predates a current
    /// security property is upgraded and not refused. A file of a later format is refused
    /// with [`KeyStoreTooNew`](super::KeyStoreTooNew): there is no way down.
    pub fn open_and_migrate(path: impl AsRef<std::path::Path>, passphrase: &str) -> Result<Self> {
        // The permissive door: this is the one function allowed to open a store
        // that predates a current security property, because it is the one that
        // repairs it. `open` refuses them and points here.
        let store = Self::open_permissively(path.as_ref(), passphrase)?;
        if store.migrate_if_needed(passphrase)? {
            // Re-open strictly. The upgraded file must satisfy `open` on its own
            // terms — if it does not, the migration did not finish the job and
            // saying so beats handing back a store nobody checked. The lock moves
            // to the new handle and is not released in between, so the file is
            // never open without one.
            Self::open_strictly(passphrase, store.lock)
        } else {
            Ok(store)
        }
    }

    /// If this store predates a current security property, re-encrypt every
    /// record under the Argon2id-derived key, bound to its own fingerprint, and
    /// persist it with an integrity tag.
    ///
    /// Returns `true` if migration ran, `false` if the store was already in the
    /// current format. This object's `self.cipher` still holds the old key
    /// afterwards, which is why `open_and_migrate` re-opens the file.
    ///
    /// `pub(crate)` because nothing outside the crate can hold a store it would
    /// migrate: `open` refuses every such store, so a public caller only ever
    /// got `false` back. `open_and_migrate` is the one way to upgrade a store.
    pub(crate) fn migrate_if_needed(&self, passphrase: &str) -> Result<bool> {
        // Three things can require an upgrade and they are not independent: a
        // legacy-KDF store also lacks an integrity tag and record binding. One
        // pass re-encrypts every record under the current key with its
        // fingerprint as associated data and rewrites the envelope, which
        // satisfies all three at once.
        let Some(reason) = self.upgrade_needed else {
            return Ok(false);
        };

        tracing::info!(?reason, "upgrading key store to the current format");

        // Decrypt all records with the old cipher, re-encrypt with the new one.
        let new_key = derive_aes_key_argon2(passphrase, &self.salt)?;
        let new_cipher = Aes256Gcm::new(&new_key);

        let mut map = self.records.write().expect("key store write lock");
        let mut migrated = KeyRecordMap::with_capacity(map.len());

        for (id, record) in map.iter() {
            // Decrypt with legacy cipher.
            let nonce = <&Nonce<U12>>::try_from(record.nonce.as_slice()).map_err(|_| {
                anyhow::anyhow!(
                    "stored nonce is not 12 bytes ({} bytes) for key {id} — corrupt or legacy record",
                    record.nonce.len()
                )
            })?;
            // Read with whatever binding the *stored* record has, write with the
            // current one.
            let opened = if self.records_bound {
                self.cipher.decrypt(
                    nonce,
                    aes_gcm::aead::Payload {
                        msg: record.encrypted_signing_key.as_ref(),
                        aad: record.fingerprint.as_bytes(),
                    },
                )
            } else {
                self.cipher
                    .decrypt(nonce, record.encrypted_signing_key.as_ref())
            };
            // Cleared on every exit, the refusals below included.
            let raw = Zeroizing::new(opened.map_err(|_| {
                anyhow::anyhow!("AES-GCM decrypt failed during migration for key {id}")
            })?);

            // The decrypted private key is the authenticated value; the public key
            // and fingerprint beside it are plaintext metadata. Check them against
            // the private key before they are written under a fresh integrity tag.
            let public =
                super::entry::SigningMaterial::from_secret(record.algorithm, raw.as_slice())
                    .map_err(|e| anyhow::anyhow!("stored signing key for {id}: {e}"))?
                    .public_key();
            let derived_hex = hex::encode(public.as_bytes());
            let derived_fingerprint = hex::encode(Sha256::digest(public.as_bytes()));
            anyhow::ensure!(
                record.verifying_key_hex == derived_hex
                    && record.fingerprint == derived_fingerprint,
                "stored public key for {id} does not match its private key; \
                 refusing to migrate the store"
            );

            // Re-encrypt with new cipher + fresh nonce.
            let mut nonce_bytes = [0u8; 12];
            crate::os_rng().fill_bytes(&mut nonce_bytes);
            let new_nonce = <&Nonce<U12>>::from(&nonce_bytes);
            let encrypted = new_cipher
                .encrypt(
                    new_nonce,
                    aes_gcm::aead::Payload {
                        msg: raw.as_slice(),
                        aad: record.fingerprint.as_bytes(),
                    },
                )
                .map_err(|_| anyhow::anyhow!("AES-GCM encrypt failed during migration"))?;

            migrated.insert(
                id.clone(),
                KeyRecord {
                    encrypted_signing_key: encrypted,
                    nonce: nonce_bytes.to_vec(),
                    ..record.clone()
                },
            );
        }

        self.commit(&mut map, migrated)
            .context("Failed to persist migrated key store")?;

        drop(map);
        *self.needs_migration.write().expect("lock") = false;

        // self.cipher still holds the old key; callers must use open_and_migrate
        // (which re-opens the file) rather than continuing to use this object.
        tracing::info!("key store upgraded to the current format");
        Ok(true)
    }
}
