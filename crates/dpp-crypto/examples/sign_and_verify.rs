//! Example: open a keystore, generate a signing key, and sign a payload as a
//! compact JWS.
//!
//! Run with: `cargo run -p dpp-crypto --example sign_and_verify`

// An example shows its result, so it prints.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use dpp_crypto::jws::{signer, verifier};
use dpp_crypto::keystore::KeyStore;
use serde_json::json;

fn main() {
    // `KeyStore::create` makes the file and `KeyStore::open` reads one that exists,
    // so the path is a real decision: a deployment passes a configured location
    // outside the source tree. This example uses a temp path and removes it on the
    // way out.
    let path = std::env::temp_dir().join(format!("odal-example-{}.json", std::process::id()));

    // A deployment reads its passphrase from wherever it keeps secrets, and never from its
    // source. This store lives for one run, so it gets a new one.
    let passphrase = uuid::Uuid::now_v7().to_string();
    let store = KeyStore::create(&path, &passphrase).expect("create keystore");
    store.generate_key("issuer").expect("generate key");

    println!("=== Keystore ===\n");
    println!("  path:     {}", path.display());
    println!("  kdf:      Argon2id, HMAC-SHA256 over the stored records");

    let public = store
        .public_key("issuer")
        .expect("the key was just generated");
    println!("  key:      issuer");
    println!("  public:   {}", public.verifying_key_hex);
    println!("  revoked:  {}", public.revoked);

    println!("\n=== Signing ===\n");

    let payload = json!({ "product": "battery", "status": "published" });
    // The kid travels in the JWS header so a verifier can pick the right key
    // out of a DID document that may list several, rotated ones included. It is
    // the key's thumbprint URI here; a token verified through a DID document
    // would carry the DID URL of the verification method that ends in it.
    let kid = public.thumbprint_uri().expect("a valid public key");
    let jws = signer::sign(&store, "issuer", &payload, &kid).expect("sign");
    let kid = verifier::extract_kid_from_jws(&jws).expect("kid present");
    println!("  payload:  {payload}");
    println!("  kid:      {kid}");
    println!("  jws:      {}…", &jws[..jws.len().min(48)]);

    let segments = jws.split('.').count();
    println!("  segments: {segments} (header.payload.signature)");

    std::fs::remove_file(&path).ok();
    // The lock file the open made beside it, which is left behind when a handle drops.
    std::fs::remove_file(path.with_extension("json.lock")).ok();
}
