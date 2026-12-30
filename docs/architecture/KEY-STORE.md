# The key store file

`KeyStore` keeps signing keys in one encrypted file. This page is for whoever runs an
application that uses it: what the file holds, what stops it from opening, and what to do
about back-ups, a lost passphrase and a stolen key. The calls themselves are in
[IDENTITY.md §4](IDENTITY.md#4-key-management-dpp-crypto). A key kept in a device or a
service needs a backend of your own and none of this.

---

## 1. What the file holds

A JSON file, format 4 today.

| Part | Protected how |
|---|---|
| The private keys | Encrypted one by one with AES-256-GCM, under a key derived from the passphrase with Argon2id. Each is bound to its own fingerprint, so two cannot be swapped |
| Key names, public keys, algorithms, and which keys are revoked | Readable, and covered by an HMAC-SHA256 tag under a second key from the same passphrase. A changed file does not open |
| The salt and the name of the derivation | Readable, and covered by the same tag |
| The format number | Readable, and not covered. A lowered number does not open a file: its keys then fail to decrypt, or it is refused |

On Unix the file can be read by its owner alone (`0600`), from the first save on. On other
systems it takes the permissions of its directory. Beside it lies `<store file>.lock`, which
is empty. Leave it there.

A save writes a second file, syncs it and renames it over the first, so a crash leaves the
old store or the new one and never half of one. When the second file has
served and cannot be removed, the log names it ("could not remove a temporary copy of the key
store"). Delete that file: it is a copy of your keys, under the passphrase it was written with.

---

## 2. What stops it from opening

| Error | What happened | What to do |
|---|---|---|
| `KeyStoreMissing` | No file at that path | Check the path and the volume. Make a store with `KeyStore::create` only when you are sure there never was one: a new store is a new identity |
| "resolve the key store's directory" | The directory of the file does not exist, as when a volume is not mounted | Mount it. This one has no error type of its own |
| `KeyStoreLocked` | Another handle has it open, here or in another process | Wait for the old process to end, then open it again. Nothing retries for you |
| `KeyStoreTooNew` | A later release wrote it | Run that release or a later one. The file is unchanged |
| A store that "predates" a protection | An earlier release wrote it, and `open` does not accept it | `KeyStore::open_and_migrate`, which upgrades it in place |
| `KeyStoreTooOld` | It does not name Argon2id as its key derivation: it is from before 0.1.0, or the file was changed. Its keys are encrypted under a bare SHA-256 of the passphrase, which is fast to guess, so it is no longer read | If it is that old, open it once with `dpp-crypto` 0.26, through `KeyStore::open_and_migrate`, and it opens here. If it is not, restore the back-up |
| "key store integrity check failed" | The passphrase is wrong, **or** the file was changed. The two cannot be told apart, although the text speaks of tampering | Try the right passphrase, then the back-up |

An application opens its store like this:

```rust
use dpp_crypto::keystore::{KeyStore, KeyStoreLocked, KeyStoreMissing};
use std::path::Path;

fn open_at_start(path: &Path, passphrase: &str) -> Result<KeyStore, String> {
    KeyStore::open_and_migrate(path, passphrase).map_err(|error| {
        if error.is::<KeyStoreMissing>() {
            format!("{error}. Is the volume mounted? No store was made.")
        } else if error.is::<KeyStoreLocked>() {
            format!("{error}. Is the previous process still running?")
        } else {
            format!("{error:#}")
        }
    })
}
# fn main() {
#     let folder = std::env::temp_dir().join(format!("key-store-guide-{}", std::process::id()));
#     std::fs::create_dir_all(&folder).unwrap();
#     let missing = open_at_start(&folder.join("keys.json"), "a passphrase");
#     std::fs::remove_dir_all(&folder).unwrap();
#     assert!(missing.err().unwrap().contains("No store was made"));
# }
```

---

## 3. Upgrading, and going back

`open_and_migrate` rewrites an older file in the current format and does nothing to a
current one. **There is no way back**: an earlier release refuses the upgraded file. Copy
the file before you install a release whose changelog names a new key store format.

Releases from before the lock existed take no lock. Never run one against a file that a
newer release has open: it would save over the newer one's keys.

---

## 4. Back-ups

Copy the store file. Because a save replaces it in one step, a copy taken at any moment is a
whole store. Keep the passphrase somewhere else: whoever has both has your keys.

Take a new copy **after every change to the keys**: a new key, a rotation, a revocation. An
old copy is worse than it looks:

| Since the copy, you | After restoring it |
|---|---|
| rotated a key | The newer key is gone. Passports it signed stop verifying, because the DID document built from this store does not list it |
| revoked a key | It is valid again, and would be published again. Revoke it again before you publish the DID document or sign anything |

---

## 5. When something is lost or stolen

| | What it means | What to do |
|---|---|---|
| The passphrase is lost | The private keys are gone. Nothing recovers them, and nobody can reset it | Keep the DID document you last published online: it holds public keys, and the passports already signed still verify against it. Make a new store. The library builds a DID document from one key backend, so listing the old public keys beside the new key needs a backend of your own |
| The file was copied | Whoever has it can try passphrases for as long as they like. Argon2id makes each try slow, and a short passphrase still falls | Treat the keys as stolen |
| The current key was stolen | Others can sign as you | `revoke_and_rotate`. **Every passport the key signed stops verifying** until it is published again as a new version |

Three things the library does not do today:

- **Change the passphrase of a store.**
- **Move a key from one store to another.** No call hands out a private key.
- **Revoke a key that was already rotated out.** `revoke_and_rotate` revokes the current key
  and every copy of it, and not an earlier one. If you suspect a key, revoke it, and do not
  rotate it first.
