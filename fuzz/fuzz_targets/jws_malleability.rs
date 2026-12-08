#![no_main]
//! Mutate compact and flattened JWS tokens signed under fixture-backed keys.
//! The key material comes from the local cryptography test fixtures; mutations
//! exercise input handling after a signature that would otherwise verify.
//! Property: an accepted mutation has the same protected, payload, and signature
//! parts as the token that was signed, or, for ECDSA, the same protected and payload
//! parts with the other signature ECDSA accepts for them, `(R, n - S)`. Verification
//! accepts a high-S signature by design, so every ECDSA token has that second form;
//! the seeds assert that it verifies, because random edits never produce it.

use std::sync::LazyLock;

use arbitrary::Arbitrary;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use dpp_crypto::jws::algorithm::KeyAlgorithm;
use dpp_crypto::jws::signer::sign_typed_with;
use dpp_crypto::jws::{PublicKey, verifier::verify_jws_with_payload, verify_jws};
use dpp_crypto::keystore::KeyEntry;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

#[derive(Arbitrary, Debug)]
struct Input {
    seed: u8,
    edits: Vec<Edit>,
}

#[derive(Arbitrary, Debug)]
struct Edit {
    position: usize,
    bit: u8,
    byte: u8,
    operation: Operation,
}

#[derive(Arbitrary, Clone, Copy, Debug)]
enum Operation {
    FlipBit,
    Insert,
    Delete,
    Replace,
}

struct Seed {
    input: String,
    parts: [String; 3],
    /// For ECDSA, the signature part of the `(R, n - S)` form of the same signature.
    twin: Option<String>,
    public_key: PublicKey,
    flattened: bool,
}

static SEEDS: LazyLock<Vec<Seed>> = LazyLock::new(build_seeds);

/// The other signature ECDSA verification accepts for the same message, `(R, n - S)`,
/// as a base64url signature part; `None` for Ed25519, which is verified strictly.
fn ecdsa_twin(public_key: &PublicKey, signature: &str) -> Option<String> {
    macro_rules! twin {
        ($curve:ident, $bytes:expr) => {{
            let parsed = $curve::ecdsa::Signature::from_slice($bytes).expect("an ECDSA signature");
            let (r, s) = parsed.split_scalars();
            $curve::ecdsa::Signature::from_scalars(r.to_bytes(), (-*s).to_bytes())
                .expect("n - S is a valid scalar")
                .to_bytes()
                .to_vec()
        }};
    }
    let bytes = URL_SAFE_NO_PAD
        .decode(signature)
        .expect("the signature part is base64url");
    let twin = match public_key.algorithm() {
        KeyAlgorithm::EcdsaP256 => twin!(p256, &bytes),
        KeyAlgorithm::EcdsaP384 => twin!(p384, &bytes),
        KeyAlgorithm::EcdsaP521 => twin!(p521, &bytes),
        _ => return None,
    };
    Some(URL_SAFE_NO_PAD.encode(twin))
}

fn build_seeds() -> Vec<Seed> {
    let fixtures = [
        include_str!("../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-ed25519.json"),
        include_str!("../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-p256.json"),
        include_str!("../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-p384.json"),
        include_str!("../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-p521.json"),
    ];
    let payloads = [
        json!({"sub": "did:example:holder", "iat": 1_700_000_000}),
        json!({"active": true, "items": ["one", "two"]}),
        json!({"issuer": "https://issuer.example", "purpose": "signed fixture"}),
    ];
    let mut seeds = Vec::new();
    for fixture in fixtures {
        let document: Value = serde_json::from_str(fixture).expect("a JWS key fixture");
        let jwk = document["secretKeyJwk"].clone();
        let key = KeyEntry::from_private_jwk(&jwk).expect("fixture private JWK");
        let public_key = key.public_key().clone();
        for payload in &payloads {
            let compact = sign_typed_with(
                &key,
                payload,
                "did:web:example.com#fixture-key",
                None,
                None,
            )
            .expect("sign fixture payload");
            let repeated = sign_typed_with(
                &key,
                payload,
                "did:web:example.com#fixture-key",
                None,
                None,
            )
            .expect("repeat fixture signature");
            assert_eq!(compact, repeated, "fixture signing is deterministic");

            let parts: [String; 3] = compact
                .split('.')
                .map(str::to_owned)
                .collect::<Vec<_>>()
                .try_into()
                .expect("compact JWS has three parts");
            let twin = ecdsa_twin(&public_key, &parts[2]);
            let seed = Seed {
                input: compact,
                parts: parts.clone(),
                twin: twin.clone(),
                public_key: public_key.clone(),
                flattened: false,
            };
            assert!(is_verified(&seed.input, &seed));
            if let Some(twin) = &twin {
                let twin_token = format!("{}.{}.{twin}", parts[0], parts[1]);
                assert!(
                    is_verified(&twin_token, &seed),
                    "verification accepts high-S, so the (R, n - S) form verifies too"
                );
            }
            seeds.push(seed);
            let flattened = serde_json::to_string(&json!({
                "protected": parts[0],
                "payload": parts[1],
                "signature": parts[2],
            }))
            .expect("flattened JWS JSON");
            let seed = Seed {
                input: flattened,
                parts,
                twin,
                public_key: public_key.clone(),
                flattened: true,
            };
            assert!(is_verified(&seed.input, &seed));
            seeds.push(seed);
        }
    }
    seeds
}

fn accepted_parts(token: &str) -> Option<[String; 3]> {
    if let Ok(value) = serde_json::from_str::<Value>(token) {
        return Some([
            value.get("protected")?.as_str()?.to_owned(),
            value.get("payload")?.as_str()?.to_owned(),
            value.get("signature")?.as_str()?.to_owned(),
        ]);
    }
    token
        .split('.')
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .try_into()
        .ok()
}

fn is_verified(token: &str, seed: &Seed) -> bool {
    if seed.flattened {
        verify_jws_with_payload(token, &seed.public_key).is_ok()
    } else {
        verify_jws(token, &seed.public_key).is_ok()
    }
}

fn mutate(seed: &str, edits: &[Edit]) -> Vec<u8> {
    let mut bytes = seed.as_bytes().to_vec();
    for edit in edits {
        match edit.operation {
            Operation::Insert => {
                let position = edit.position % (bytes.len() + 1);
                bytes.insert(position, edit.byte);
            }
            Operation::FlipBit if !bytes.is_empty() => {
                let position = edit.position % bytes.len();
                bytes[position] ^= 1 << (edit.bit % 8);
            }
            Operation::Delete if !bytes.is_empty() => {
                let position = edit.position % bytes.len();
                bytes.remove(position);
            }
            Operation::Replace if !bytes.is_empty() => {
                let position = edit.position % bytes.len();
                bytes[position] = edit.byte;
            }
            _ => {}
        }
    }
    bytes
}

fuzz_target!(|input: Input| {
    let seed = &SEEDS[usize::from(input.seed) % SEEDS.len()];
    let mutated = mutate(&seed.input, &input.edits);
    if mutated == seed.input.as_bytes() {
        assert!(is_verified(&seed.input, seed));
        return;
    }
    let Ok(mutated) = std::str::from_utf8(&mutated) else {
        return;
    };
    if is_verified(mutated, seed) {
        let accepted = accepted_parts(mutated);
        let twin = seed
            .twin
            .as_ref()
            .map(|twin| [seed.parts[0].clone(), seed.parts[1].clone(), twin.clone()]);
        assert!(
            accepted.as_ref() == Some(&seed.parts) || (twin.is_some() && accepted == twin),
            "accepted a token with changed signed parts: {mutated:?}"
        );
    }
});