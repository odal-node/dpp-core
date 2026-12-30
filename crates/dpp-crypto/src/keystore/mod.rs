//! AES-256-GCM encrypted Ed25519 key store with Argon2id key derivation.
//!
//! Keys are stored as JSON on disk, encrypted per-record with a unique nonce.
//! Rotation archives the current key and generates a fresh one; revocation
//! marks a key as compromised so it is excluded from the published DID document.
//!
//! ## Module layout
//!
//! - `backend`: [`KeyBackend`], where signing keys live, which [`KeyStore`] implements.
//! - `signer`: [`KeySigner`], the private half of a key that is not held in memory.
//! - `memory`: `MemoryKeyStore`, a second backend, behind the `test-utils` feature.
//! - `entry`: [`KeyEntry`], the key handed back to callers, which signs.
//! - `error`: [`PrivateJwkError`], why a JWK was refused as a private key,
//!   [`KeyStoreLocked`], why a store was refused because it is open elsewhere,
//!   [`KeyStoreMissing`], why an open found no store, [`KeyStoreTooNew`], why a store
//!   written by a later release was refused, [`KeyStoreTooOld`], why one from before
//!   Argon2id was,
//!   [`KeyRemoved`], why an entry refused to sign because its key was replaced, and
//!   [`KeyStoreClosed`], why one refused because its store was dropped.
//! - `revocation`: the cells through which a revocation, a replacement and the drop of a file
//!   store reach the entries the store has already handed out.
//! - `lock`: the exclusive lock on `<store file>.lock` that gives a store one handle.
//! - `private_jwk` — [`KeyEntry::from_private_jwk`], which builds a key pair from the
//!   private JWK of a key someone else generated, in memory only.
//! - `store` — [`KeyStore`] itself: the encrypted record map and its
//!   open/generate/load/persist paths.
//! - `crypto`, `rotation`, `migration` — key derivation, rotation, and
//!   legacy-format migration, each already a focused file.
//!
//! ## Making and opening a store
//!
//! [`KeyStore::create`] makes a store, and writes it at once, empty. It refuses a path
//! where a file already is, so it cannot replace a store and the keys in it.
//!
//! The two doors that open a store read one that exists. A path with no file is
//! refused with [`KeyStoreMissing`], so a mistyped path, or a volume that is not
//! mounted, fails at the open and does not turn into a new, empty store.
//!
//! [`KeyStore::open`] refuses a store that predates any current security
//! property and names which one — see [`UpgradeNeeded`].
//! [`KeyStore::open_and_migrate`] opens it anyway, upgrades it in place, and
//! then re-opens strictly. Production callers want the second; it is a no-op for
//! a store already in the current format.
//!
//! Neither door opens a file of a later format than this build writes. It is refused with
//! [`KeyStoreTooNew`] and left as it is, so a host that goes back to an earlier release
//! learns that, and loses nothing. Nor does either open one from before Argon2id: that is
//! [`KeyStoreTooOld`], and the error says how to upgrade it.
//!
//! ## One handle per file
//!
//! `create` and either door take an exclusive lock on `<store file>.lock` and hold it for the
//! life of the handle, so a second open of the same file, from this process or
//! another, is refused at once with [`KeyStoreLocked`]. A handle's in-memory records
//! are then the file's, and no write can discard another handle's key. See
//! [`KeyStore`] for why the lock is on a sibling file, and for what it does not stop.

mod backend;
mod crypto;
mod entry;
mod error;
mod lock;
#[cfg(any(test, feature = "test-utils"))]
mod memory;
mod migration;
mod private_jwk;
mod revocation;
mod rotation;
mod signer;
mod store;
#[cfg(test)]
mod tests;

pub use backend::KeyBackend;
pub use entry::KeyEntry;
#[cfg(test)]
pub(crate) use entry::SigningMaterial;
pub use error::{
    KeyRemoved, KeyRevoked, KeyStoreClosed, KeyStoreLocked, KeyStoreMissing, KeyStoreTooNew,
    KeyStoreTooOld, PrivateJwkError, SignError,
};
#[cfg(any(test, feature = "test-utils"))]
pub use memory::MemoryKeyStore;
pub use signer::KeySigner;
pub use store::{KeyStore, PublicKeyInfo, UpgradeNeeded};
