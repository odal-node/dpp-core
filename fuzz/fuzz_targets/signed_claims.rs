#![no_main]
//! Claims signed by an issuer with a genuine key. The fuzzer writes the claims and the
//! target signs them, so every input passes the signature check and reaches the code after
//! it, which `vc_verify` never does.
//! Properties: a verifier never panics; what it returns is what was signed; and a token it
//! accepts is inside its own `exp` and `nbf` and names this verifier's audience, both read
//! here from the claims. An access credential that names passports, or is a purchaser's, opens
//! nothing to somebody who does not say which passport they ask for.
//!
//! The first byte picks the format, the rest is the claims as text. For the SD-JWT formats
//! each further line is a Disclosure, and `#1` to `#9` stand for the digest of that line, so
//! the fuzzer can place a digest anywhere without having to compute one.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::DateTime;
use dpp_crypto::cose::sign_sign1;
use dpp_crypto::jws::{PublicKey, canonicalize};
use dpp_crypto::keystore::KeyEntry;
use dpp_crypto::sd_jwt::digest_of;
use dpp_vc::credential::{authenticate_access_credential_with_reason, verify_credential_claims};
use dpp_vc::jose::{
    KeyBindingRequirement, VerifyOptions, verify_credential, verify_credential_cose,
    verify_credential_sd_jwt, verify_presentation, verify_presentation_cose,
    verify_presentation_sd_jwt,
};
use dpp_vc::token_status_list::StatusListToken;
use dpp_vc::{CLOCK_SKEW_TOLERANCE, SnapshotBound, verify_snapshot_bound};
use libfuzzer_sys::fuzz_target;
use serde_json::{Map, Value, json};

const NOW: i64 = 1_789_000_000;
const AUDIENCE: &str = "https://verifier.example";
const ISSUER: &str = "did:web:issuer.example";
const KID: &str = "did:web:issuer.example#key-1";
const VCT: &str = "urn:example:vct";
const FORMATS: u8 = 10;

static KEY: LazyLock<KeyEntry> = LazyLock::new(|| {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../crates/dpp-crypto/src/jws/fixtures/w3c-vc-jose-cose/vm-ed25519.json"
    ))
    .expect("a key fixture");
    KeyEntry::from_private_jwk(&fixture["secretKeyJwk"]).expect("the fixture's private key")
});

static PUBLIC_KEY: LazyLock<PublicKey> = LazyLock::new(|| KEY.public_key());

static DID_DOCUMENT: LazyLock<Value> = LazyLock::new(|| {
    json!({
        "id": ISSUER,
        "verificationMethod": [{
            "id": KID,
            "type": "JsonWebKey",
            "controller": ISSUER,
            "publicKeyJwk": PUBLIC_KEY.jwk(),
        }],
        "assertionMethod": [KID],
    })
});

/// One accepted input per format. Without them a target whose signing went wrong would
/// refuse everything and look like one that found nothing.
static ACCEPTED: LazyLock<()> = LazyLock::new(|| {
    // Each is valid at `NOW` and no longer a second later, so `check` also sees the refusal.
    for seed in [
        include_bytes!("../seeds/signed_claims/credential-jose").as_slice(),
        include_bytes!("../seeds/signed_claims/presentation-jose"),
        include_bytes!("../seeds/signed_claims/credential-cose"),
        include_bytes!("../seeds/signed_claims/presentation-cose"),
        include_bytes!("../seeds/signed_claims/credential-sd-jwt"),
        include_bytes!("../seeds/signed_claims/presentation-sd-jwt"),
        include_bytes!("../seeds/signed_claims/sd-jwt-vc"),
        include_bytes!("../seeds/signed_claims/status-token"),
        include_bytes!("../seeds/signed_claims/snapshot"),
        include_bytes!("../seeds/signed_claims/access-credential"),
    ] {
        assert!(
            check(seed),
            "a valid input is refused: {}",
            String::from_utf8_lossy(seed)
        );
    }
});

fn compact(typ: &str, cty: Option<&str>, payload: &[u8]) -> String {
    let mut header = json!({ "alg": "EdDSA", "kid": KID, "typ": typ });
    if let Some(cty) = cty {
        header["cty"] = json!(cty);
    }
    let signed = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(payload)
    );
    let signature = KEY.sign(signed.as_bytes()).expect("signs");
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
}

/// The claims on the first line and a Disclosure on each line after it, signed.
fn sd_jwt(typ: &str, cty: Option<&str>, text: &str) -> String {
    let mut lines: Vec<String> = text.split('\n').take(10).map(str::to_owned).collect();
    let mut disclosures = Vec::new();
    // Backwards: a line can hold the digest of a later one, as a nested Disclosure does.
    for index in (1..lines.len()).rev() {
        let encoded = URL_SAFE_NO_PAD.encode(&lines[index]);
        let digest = digest_of(&encoded);
        for line in &mut lines[..index] {
            *line = line.replace(&format!("#{index}"), &digest);
        }
        disclosures.push(encoded);
    }
    let mut token = compact(typ, cty, lines[0].as_bytes());
    for disclosure in disclosures.iter().rev() {
        token.push('~');
        token.push_str(disclosure);
    }
    token.push('~');
    token
}

/// `exp` and `nbf` by RFC 7519 sections 4.1.4 and 4.1.5, with no leeway.
fn assert_in_time(claims: &Map<String, Value>, now: i64) {
    let at = now as f64;
    if let Some(exp) = claims.get("exp") {
        assert!(
            exp.as_f64().is_some_and(|exp| at < exp),
            "accepted at {now} with exp {exp}"
        );
    }
    if let Some(nbf) = claims.get("nbf") {
        assert!(
            nbf.as_f64().is_some_and(|nbf| nbf <= at),
            "accepted at {now} with nbf {nbf}"
        );
    }
}

/// `aud` by RFC 7519 section 4.1.3.
fn assert_for_this_verifier(claims: &Map<String, Value>) {
    let named = match claims.get("aud") {
        None => true,
        Some(Value::Array(audiences)) => audiences.iter().any(|aud| aud == AUDIENCE),
        Some(aud) => aud == AUDIENCE,
    };
    assert!(named, "accepted for {AUDIENCE} with aud {}", claims["aud"]);
}

/// No digest array is left at any depth (RFC 9901 section 7.1, step 3.e).
fn assert_processed(value: &Value) {
    match value {
        Value::Object(map) => {
            assert!(
                !map.contains_key("_sd"),
                "an `_sd` array is left in {value}"
            );
            map.values().for_each(assert_processed);
        }
        Value::Array(items) => items.iter().for_each(assert_processed),
        _ => {}
    }
}

fn object(claims: &Value) -> &Map<String, Value> {
    claims.as_object().expect("accepted claims are an object")
}

/// Whether the claims are accepted. A token accepted at `NOW` is verified again a second to
/// either side, where a missing time check shows without the fuzzer having to find a date.
fn check(data: &[u8]) -> bool {
    let accepted = accepts(data, NOW);
    if accepted {
        accepts(data, NOW - 1);
        accepts(data, NOW + 1);
    }
    accepted
}

/// Whether the verifier of the chosen format accepts the claims at `seconds`. They are held
/// to the properties above when it does.
fn accepts(data: &[u8], seconds: i64) -> bool {
    let Some((format, claims)) = data.split_first() else {
        return false;
    };
    let key = &*PUBLIC_KEY;
    let options = VerifyOptions::new().at(seconds).for_audience(AUDIENCE);
    let now = DateTime::from_timestamp(seconds, 0).expect("a time near a fixed one");
    let unbound = KeyBindingRequirement::NotRequired;
    let text = std::str::from_utf8(claims).ok();

    match format % FORMATS {
        0 => {
            let Ok(found) = verify_credential(&compact("vc+jwt", Some("vc"), claims), key, options)
            else {
                return false;
            };
            assert_eq!(Some(&found), serde_json::from_slice(claims).ok().as_ref());
            assert_in_time(object(&found), seconds);
            assert_for_this_verifier(object(&found));
        }
        1 => {
            let token = compact("vp+jwt", Some("vp"), claims);
            let Ok(found) = verify_presentation(&token, key, options) else {
                return false;
            };
            assert_eq!(
                Some(found.payload()),
                serde_json::from_slice(claims).ok().as_ref()
            );
            assert_in_time(object(found.payload()), seconds);
            assert_for_this_verifier(object(found.payload()));
            // The credentials inside are the holder's to choose, signed or not.
            for envelope in found.envelopes() {
                let _ = envelope.verify(key, options, &unbound);
            }
        }
        2 | 3 => {
            let (typ, cty) = if format % FORMATS == 2 {
                ("vc+cose", "vc")
            } else {
                ("vp+cose", "vp")
            };
            let message = sign_sign1(&KEY, claims, KID.as_bytes(), Some(typ), Some(cty))
                .expect("signs any payload");
            let found = if typ == "vc+cose" {
                verify_credential_cose(&message, key, options).ok()
            } else {
                verify_presentation_cose(&message, key, options)
                    .ok()
                    .map(|found| found.payload().clone())
            };
            // Its time and audience are CWT claims in the header, which this does not fuzz.
            let Some(found) = found else { return false };
            assert_eq!(Some(found), serde_json::from_slice(claims).ok());
        }
        4 | 5 => {
            let Some(text) = text else { return false };
            let found = if format % FORMATS == 4 {
                let token = sd_jwt("vc+sd-jwt", Some("vc"), text);
                verify_credential_sd_jwt(&token, key, options, &unbound).ok()
            } else {
                let token = sd_jwt("vp+sd-jwt", Some("vp"), text);
                verify_presentation_sd_jwt(&token, key, options, &unbound)
                    .ok()
                    .map(|found| found.payload().clone())
            };
            let Some(found) = found else { return false };
            assert_in_time(object(&found), seconds);
            assert_for_this_verifier(object(&found));
            assert_processed(&found);
        }
        6 => {
            let Some(text) = text else { return false };
            let token = sd_jwt("dc+sd-jwt", None, text);
            let Ok(found) = dpp_vc::sd_jwt_vc::verify(&token, key, VCT, now, None, options) else {
                return false;
            };
            assert_eq!(found.get("vct"), Some(&json!(VCT)));
            assert!(found.get("iss").is_some_and(Value::is_string));
            assert_in_time(&found, seconds);
            assert_for_this_verifier(&found);
            assert_processed(&Value::Object(found));
        }
        7 => {
            let token = compact("statuslist+jwt", None, claims);
            if StatusListToken::verify(&token, key, now).is_err() {
                return false;
            }
            let claims: Value = serde_json::from_slice(claims).expect("accepted claims are JSON");
            assert_in_time(object(&claims), seconds);
        }
        8 => {
            let Ok(Value::Object(mut document)) = serde_json::from_slice::<Value>(claims) else {
                return false;
            };
            document.remove("snapshotJwsSignature");
            let Ok(covered) = canonicalize(&Value::Object(document.clone())) else {
                return false;
            };
            document.insert(
                "snapshotJwsSignature".to_owned(),
                json!(compact("JOSE", None, &covered)),
            );
            match verify_snapshot_bound(&Value::Object(document), key, now) {
                SnapshotBound::Current { valid_until, .. } => {
                    assert!(now <= valid_until + CLOCK_SKEW_TOLERANCE);
                }
                SnapshotBound::Expired { valid_until, .. } => assert!(now > valid_until),
                SnapshotBound::Unproven(reason) => {
                    assert!(
                        !reason.contains("different bytes") && !reason.contains("does not verify"),
                        "a genuine proof is refused: {reason}"
                    );
                    return false;
                }
                other => panic!("the proof was just attached, and the answer is {other:?}"),
            }
        }
        _ => {
            let token = compact("vc+jwt", None, claims);
            let Ok(found) = authenticate_access_credential_with_reason(&token, &DID_DOCUMENT)
            else {
                return false;
            };
            assert_eq!(found.issuer, ISSUER, "accepted for another issuer");
            if verify_credential_claims(&found, None, &[], now).is_valid() {
                assert!(found.valid_from <= now && now <= found.valid_until);
                let claims: Value =
                    serde_json::from_slice(claims).expect("accepted claims are JSON");
                let subject = &claims["credentialSubject"];
                let named = subject["passports"].as_array();
                assert!(named.is_none_or(Vec::is_empty), "{subject}");
                let role = subject["role"].as_str().unwrap_or_default();
                assert!(!role.starts_with("purchaser"), "{subject}");
            }
        }
    }
    true
}

fuzz_target!(|data: &[u8]| {
    LazyLock::force(&ACCEPTED);
    check(data);
});
