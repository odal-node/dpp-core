#![no_main]
//! A holder's presentation of a genuinely signed SD-JWT, tampered with. The fuzzer drops,
//! repeats, swaps, rewrites and adds Disclosures, and edits the serialised token.
//! Property: a verifier refuses the whole token, or every Disclosure in it is one the issuer
//! made, given once, and the claims it returns are the issuer's with exactly those revealed.
//! A verifier that skips a Disclosure it cannot match returns fewer claims than it was given
//! and says nothing, which RFC 9901 section 7.1 step 5 forbids.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use arbitrary::Arbitrary;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::DateTime;
use dpp_crypto::jws::{PublicKey, sign_typed_with};
use dpp_crypto::keystore::KeyEntry;
use dpp_crypto::sd_jwt::Disclosure;
use dpp_vc::SD_JWT_VC_TYP;
use dpp_vc::jose::VerifyOptions;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

const NOW: i64 = 1_789_000_000;
const VCT: &str = "urn:example:vct";

#[derive(Arbitrary, Debug)]
struct Input {
    /// One bit for each of the issuer's Disclosures: whether the holder starts with it.
    held: u8,
    edits: Vec<Edit>,
}

#[derive(Arbitrary, Debug)]
enum Edit {
    Repeat(u8),
    Swap(u8, u8),
    /// A Disclosure of another credential of the same issuer.
    AddForeign,
    /// A Disclosure the holder wrote: any text at all, encoded as one.
    AddWritten(Vec<u8>),
    Byte {
        position: u16,
        byte: u8,
        how: How,
    },
}

#[derive(Arbitrary, Clone, Copy, Debug)]
enum How {
    Flip,
    Insert,
    Delete,
}

struct Issued {
    key: PublicKey,
    jwt: String,
    disclosures: Vec<Disclosure>,
    foreign: Disclosure,
    /// The claims with everything revealed.
    claims: Value,
}

/// Fixed salts, so the same input always gives the same token.
fn salt(n: usize) -> String {
    URL_SAFE_NO_PAD.encode([n as u8; 16])
}

static ISSUED: LazyLock<Issued> = LazyLock::new(|| {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-ed25519.json"
    ))
    .expect("a key fixture");
    let key = KeyEntry::from_private_jwk(&fixture["secretKeyJwk"]).expect("a private key");
    let claim = |n: usize, name: &str, value: Value| {
        Disclosure::with_salt(salt(n), name, value).expect("a claim's Disclosure")
    };

    // A flat claim, one inside another, and two elements of a list, one of which holds a
    // concealed claim of its own.
    let inner = claim(1, "inner", json!("secret-1"));
    let outer = claim(2, "outer", json!({ "open": 1, "_sd": [inner.digest()] }));
    let flat = claim(3, "flat", json!("secret-3"));
    let nested = claim(4, "serial", json!("secret-4"));
    let first = Disclosure::element_with_salt(salt(5), json!("secret-5"));
    let second = Disclosure::element_with_salt(salt(6), json!({ "_sd": [nested.digest()] }));
    let payload = json!({
        "iss": "https://issuer.example",
        "vct": VCT,
        "_sd_alg": "sha-256",
        "_sd": [outer.digest(), flat.digest(), "a-decoy"],
        "parts": ["open", { "...": first.digest() }, { "...": second.digest() }],
    });
    let jwt = sign_typed_with(
        &key,
        &payload,
        "https://issuer.example#key-1",
        Some(SD_JWT_VC_TYP),
        None,
    )
    .expect("signs");
    let issued = Issued {
        key: key.public_key(),
        jwt,
        disclosures: vec![inner, outer, flat, nested, first, second],
        foreign: claim(7, "flat", json!("secret-7")),
        claims: json!({
            "iss": "https://issuer.example",
            "vct": VCT,
            "flat": "secret-3",
            "outer": { "open": 1, "inner": "secret-1" },
            "parts": ["open", "secret-5", { "serial": "secret-4" }],
        }),
    };
    let everything: Vec<String> = issued
        .disclosures
        .iter()
        .map(|disclosure| disclosure.encoded().to_owned())
        .collect();
    assert_eq!(
        accepted(&issued, &serialised(&issued.jwt, &everything)),
        Some(issued.claims.clone()),
        "the untouched credential is not accepted as issued"
    );
    issued
});

fn serialised(jwt: &str, disclosures: &[String]) -> String {
    let mut token = jwt.to_owned();
    for disclosure in disclosures {
        token.push('~');
        token.push_str(disclosure);
    }
    token.push('~');
    token
}

fn accepted(issued: &Issued, token: &str) -> Option<Value> {
    let now = DateTime::from_timestamp(NOW, 0).expect("a fixed time");
    dpp_vc::sd_jwt_vc::verify(token, &issued.key, VCT, now, None, VerifyOptions::new())
        .ok()
        .map(Value::Object)
}

/// Whether `part` is `whole` with claims and list elements left out and nothing else changed.
fn is_part_of(part: &Value, whole: &Value) -> bool {
    match (part, whole) {
        (Value::Object(part), Value::Object(whole)) => part.iter().all(|(name, value)| {
            whole
                .get(name)
                .is_some_and(|whole| is_part_of(value, whole))
        }),
        (Value::Array(part), Value::Array(whole)) => {
            let mut rest = whole.iter();
            part.iter()
                .all(|value| rest.any(|whole| is_part_of(value, whole)))
        }
        _ => part == whole,
    }
}

fuzz_target!(|input: Input| {
    let issued = &*ISSUED;
    let mut disclosures: Vec<String> = issued
        .disclosures
        .iter()
        .enumerate()
        .filter(|(n, _)| input.held & (1 << n) != 0)
        .map(|(_, disclosure)| disclosure.encoded().to_owned())
        .collect();
    let mut bytes = Vec::new();
    for edit in input.edits.iter().take(16) {
        let len = disclosures.len();
        match edit {
            Edit::Repeat(n) if len > 0 => {
                disclosures.push(disclosures[usize::from(*n) % len].clone())
            }
            Edit::Swap(a, b) if len > 0 => {
                disclosures.swap(usize::from(*a) % len, usize::from(*b) % len);
            }
            Edit::AddForeign => disclosures.push(issued.foreign.encoded().to_owned()),
            Edit::AddWritten(text) => disclosures.push(URL_SAFE_NO_PAD.encode(text)),
            Edit::Byte { .. } => bytes.push(edit),
            _ => {}
        }
    }
    let mut token = serialised(&issued.jwt, &disclosures).into_bytes();
    for edit in bytes {
        let Edit::Byte {
            position,
            byte,
            how,
        } = edit
        else {
            continue;
        };
        let position = usize::from(*position) % token.len();
        match how {
            How::Flip => token[position] ^= byte,
            How::Insert => token.insert(position, *byte),
            How::Delete if token.len() > 1 => {
                token.remove(position);
            }
            How::Delete => {}
        }
    }
    let Ok(token) = String::from_utf8(token) else {
        return;
    };
    let Some(claims) = accepted(issued, &token) else {
        return;
    };

    let mut segments: Vec<&str> = token.split('~').collect();
    assert_eq!(
        segments.pop(),
        Some(""),
        "accepted with a Key Binding JWT nobody asked for"
    );
    assert_eq!(
        segments.remove(0),
        issued.jwt,
        "accepted with another signed part"
    );
    let unique: BTreeSet<&str> = segments.iter().copied().collect();
    assert_eq!(
        unique.len(),
        segments.len(),
        "accepted with a Disclosure given twice"
    );
    for segment in &segments {
        assert!(
            issued.disclosures.iter().any(|d| d.encoded() == *segment),
            "accepted with a Disclosure the issuer did not make: {segment}"
        );
    }

    assert!(
        is_part_of(&claims, &issued.claims),
        "the claims were changed: {claims}"
    );
    let text = claims.to_string();
    for (n, disclosure) in issued.disclosures.iter().enumerate() {
        let revealed = unique.contains(disclosure.encoded());
        let marker = match n {
            0 => "secret-1",
            1 => "\"outer\"",
            2 => "secret-3",
            3 => "secret-4",
            4 => "secret-5",
            // An element whose only claim is concealed shows as an empty object.
            _ => continue,
        };
        assert_eq!(
            text.contains(marker),
            revealed,
            "{marker} is revealed or withheld against the holder's choice: {claims}"
        );
    }
});
