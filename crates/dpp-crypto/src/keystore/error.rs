//! Errors of the keystore module.
//!
// LAYOUT-DEVIATION(rule 1): it counts three public types as a file that is no longer about
// one thing, but it is a rule about types that have gravity. None of these nine has an
// `impl` block or a serde derive, and each runs 15 to 30 lines with its docs. Each is one
// way the key store refuses, and rule 14 asks for a module's failure modes to be read in
// one file without reading the module.

/// Why a JWK was refused as a private key.
///
/// One variant per rule, so a caller and each test can tell the refusals apart. No
/// variant carries a value from the JWK, so an error never prints key material.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum PrivateJwkError {
    /// No `d` member: the JWK describes a public key.
    #[error("not a private key: the JWK has no `d` member")]
    NotPrivate,
    /// `kty` and `crv` name no supported key: `OKP` with `Ed25519`, or `EC` with
    /// `P-256`, `P-384` or `P-521`.
    #[error("unsupported key: `kty` and `crv` name no supported key type and curve")]
    UnsupportedKey,
    /// `alg` is present and is not a string that names the key's algorithm.
    #[error("the `alg` member does not name the key's algorithm")]
    AlgorithmMismatch,
    /// The public members `x` (and `y`) are missing, malformed, of the wrong length,
    /// or not a point on the curve.
    #[error("the public members are not a valid public key")]
    PublicKeyInvalid,
    /// `d` is not base64url, is not the curve's field size, or is not a valid private
    /// key. For an EC curve that means zero, or at or above the group order. An Ed25519
    /// `d` is a 32-octet seed (RFC 8037 §2), and any 32 octets are one, so only the
    /// length applies to it.
    #[error("the private member `d` is not a valid private key")]
    PrivateKeyInvalid,
    /// The public key that `d` derives is not the public key in `x` and `y`.
    #[error("the private member `d` does not belong to the JWK's public key")]
    KeyPairMismatch,
}

/// A key store file is already open, in this process or another.
///
/// [`KeyStore::open`](super::KeyStore::open) and
/// [`KeyStore::open_and_migrate`](super::KeyStore::open_and_migrate) hold an exclusive
/// lock on a file beside the store for as long as the handle lives, so a store has one
/// writer. They are returned inside an `anyhow::Error`: recover this with
/// `error.downcast_ref::<KeyStoreLocked>()`.
///
/// The open is refused at once and is not retried. A host that restarts while the old
/// process is still shutting down opens the store again itself, once the old handle is
/// gone.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "key store is open elsewhere: {} is locked by another handle, in this process or \
     another, and a store has one writer at a time",
    .lock_path.display()
)]
#[non_exhaustive]
pub struct KeyStoreLocked {
    /// The lock file, `<store file>.lock`, beside the store file once any symlink to it
    /// is resolved.
    pub lock_path: std::path::PathBuf,
}

/// No key store file is at the path that was opened.
///
/// [`KeyStore::open`](super::KeyStore::open) and
/// [`KeyStore::open_and_migrate`](super::KeyStore::open_and_migrate) open a store that
/// exists and never make one, so a mistyped path, or a volume that is not mounted, is
/// refused and not answered with an empty store that the first `generate_key` would fill
/// with a new identity. [`KeyStore::create`](super::KeyStore::create) makes a store. It is
/// returned inside an `anyhow::Error`: recover it with
/// `error.downcast_ref::<KeyStoreMissing>()`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "no key store at {}: `open` reads a store that exists, and `KeyStore::create` makes one",
    .path.display()
)]
#[non_exhaustive]
pub struct KeyStoreMissing {
    /// The store file, as the lock resolved it: absolute, with any symlinked directory
    /// followed.
    pub path: std::path::PathBuf,
}

/// A key store file has a later format than this build writes.
///
/// A later release wrote it, and this one does not know what changed: it could drop a part
/// of the file at the next save, or take the file for one that was tampered with. So
/// [`KeyStore::open`](super::KeyStore::open) and
/// [`KeyStore::open_and_migrate`](super::KeyStore::open_and_migrate) refuse it before they
/// read anything else, and leave the file as it is. Open it with the release that wrote it,
/// or with a later one. It is returned inside an `anyhow::Error`: recover it with
/// `error.downcast_ref::<KeyStoreTooNew>()`.
///
/// The integrity tag does not cover the number, so it is what the file says and no proof of
/// who wrote it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "the key store at {} has format {found}, and this build knows formats up to {supported}: \
     open it with the release that wrote it, or a later one",
    .path.display()
)]
#[non_exhaustive]
pub struct KeyStoreTooNew {
    /// The store file, as the lock resolved it.
    pub path: std::path::PathBuf,
    /// The format the file states.
    pub found: u64,
    /// The latest format this build knows, which is the one it writes.
    pub supported: u32,
}

/// A key store file does not name Argon2id as its key derivation.
///
/// A store from before 0.1.0 does not. Its private keys are encrypted under a bare SHA-256
/// of the passphrase, with no salt and no cost, so whoever copied the file can try
/// passphrases at full speed. A later file whose `kdf` was removed or changed looks the
/// same. [`KeyStore::open`](super::KeyStore::open) and
/// [`KeyStore::open_and_migrate`](super::KeyStore::open_and_migrate) refuse both, and leave
/// the file as it is. It is returned inside an `anyhow::Error`: recover it with
/// `error.downcast_ref::<KeyStoreTooOld>()`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "key store {} does not name Argon2id as its key derivation. A store from before \
     dpp-crypto 0.1.0 does not: its keys are encrypted under a bare SHA-256 of the \
     passphrase, and it is no longer read. dpp-crypto 0.26 upgrades it: open it there \
     once with `KeyStore::open_and_migrate`",
    .path.display()
)]
#[non_exhaustive]
pub struct KeyStoreTooOld {
    /// The store file, as the lock resolved it.
    pub path: std::path::PathBuf,
}

/// A revoked key was asked to sign.
///
/// A key is revoked when it is compromised, and a revoked key signs nothing. Every
/// signature this crate makes passes through [`KeyEntry::sign`](super::KeyEntry::sign),
/// which refuses one. A [`KeyStore`](super::KeyStore) shares each key's revocation with
/// every entry it has handed out for it, so once
/// [`KeyStore::revoke_and_rotate`](super::KeyStore::revoke_and_rotate) returns, an entry
/// loaded before it refuses at its next signature. The remedy is a new current key:
/// `revoke_and_rotate` issues one and keeps the revoked key archived as revoked, so it stays
/// out of every published key set.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("key {fingerprint} is revoked; give it a successor with `KeyStore::revoke_and_rotate`")]
#[non_exhaustive]
pub struct KeyRevoked {
    /// The revoked key's fingerprint, the hex SHA-256 of its public key.
    pub fingerprint: String,
}

/// A key that its key store replaced was asked to sign.
///
/// [`KeyStore::generate_key`](super::KeyStore::generate_key) and
/// [`generate_key_with`](super::KeyStore::generate_key_with) replace the key under an id
/// without archiving it, so the store no longer holds the key and no key set publishes it:
/// a signature by it would never verify. An entry loaded before the replacement refuses
/// with this error. Load the current key. A rotation does not replace a key in this sense,
/// since it archives the key it retires and keeps it published.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("key {fingerprint} is no longer in its key store, which replaced it; load the current key")]
#[non_exhaustive]
pub struct KeyRemoved {
    /// The replaced key's fingerprint, the hex SHA-256 of its public key.
    pub fingerprint: String,
}

/// A key was asked to sign after the key store it came from was dropped.
///
/// A store's lock keeps every other handle off its file, so while the store is open no
/// other handle can revoke a key it holds, and the store reaches each entry it handed out
/// when it revokes one. Once the store is dropped that lock is gone: another handle can
/// open the file and revoke the key, and nothing would reach this entry. So the entry
/// refuses to sign. Open the store, and load the key again. A key the store had revoked or
/// replaced before it was dropped goes on refusing with [`KeyRevoked`] or [`KeyRemoved`]. An
/// entry from an in-memory store never refuses this way: no other handle can reach a dropped
/// in-memory store's keys, so its entries keep the state they had.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "key {fingerprint} came from a key store that is now closed, so a revocation would not \
     reach it; open the key store and load the key again"
)]
#[non_exhaustive]
pub struct KeyStoreClosed {
    /// The key's fingerprint, the hex SHA-256 of its public key.
    pub fingerprint: String,
}

/// Why a key did not sign.
///
/// [`KeyEntry::sign`](super::KeyEntry::sign) returns it, and so does a
/// [`KeySigner`](super::KeySigner), whose key may sit behind a device or a service
/// that fails for reasons a key held in memory does not.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SignError {
    /// The key is revoked, and a revoked key signs nothing.
    #[error(transparent)]
    Revoked(#[from] KeyRevoked),
    /// The key was replaced in its key store and is no longer published, so a signature by it
    /// would never verify.
    #[error(transparent)]
    Removed(#[from] KeyRemoved),
    /// The key came from a key store that has since been dropped, so a revocation would not
    /// reach it.
    #[error(transparent)]
    StoreClosed(#[from] KeyStoreClosed),
    /// The backend that holds the key could not sign: the device or service was not
    /// reachable, or refused. The text is the backend's own and carries no key material.
    #[error("the key could not sign: {0}")]
    Backend(String),
}
