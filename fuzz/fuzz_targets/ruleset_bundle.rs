#![no_main]
//! A ruleset bundle whose header, manifest and content the fuzzer writes, under a signature
//! check that answers whatever the first byte says.
//! Property: an accepted bundle was verified, its header names the pinned algorithm, its
//! content hashes to what its manifest states, and it takes effect neither after now nor
//! before the rules already in force.
//!
//! The input is three lines after the first byte: the JWS header, the manifest and the
//! content. `#hash` in the manifest stands for the content's own hash, which the fuzzer
//! could not guess.

use std::sync::LazyLock;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, TimeDelta, Utc};
use dpp_crypto::jws::canonicalize;
use dpp_crypto::sd_jwt::digest_of;
use dpp_rules::bundle::{
    AcceptancePolicy, JwsVerify, PinnedKey, RulesetError, RulesetManifest, RulesetProvenance,
    SignedBundle, verify_bundle,
};
use libfuzzer_sys::fuzz_target;
use serde_json::Value;

const NOW: &str = "2026-09-10T00:00:00Z";
const IN_FORCE: &str = "2026-03-01T00:00:00Z";
const PINNED: PinnedKey<'static> = PinnedKey {
    alg: "EdDSA",
    public_key_b64: "m4FM3_AWmxoTjYQMRJa88DtRmizWPMud7nzZ6COI5e8",
};

struct Answer(bool);

impl JwsVerify for Answer {
    fn verify(&self, _jws: &str, _key: &PinnedKey<'_>) -> Result<bool, RulesetError> {
        Ok(self.0)
    }
}

static ACCEPTED: LazyLock<()> = LazyLock::new(|| {
    // The first takes effect at `NOW`, the second at `IN_FORCE`, so `check` also sees both
    // refusals.
    for seed in [
        include_bytes!("../seeds/ruleset_bundle/accepted").as_slice(),
        include_bytes!("../seeds/ruleset_bundle/same-date-as-in-force"),
    ] {
        assert!(check(seed), "a valid bundle is refused");
    }
});

fn time(text: &str) -> DateTime<Utc> {
    text.parse().expect("a fixed time")
}

/// SHA-256 of the canonical form in hex, through the other crate's canonicaliser.
fn hash(content: &Value) -> Option<String> {
    let canonical = String::from_utf8(canonicalize(content).ok()?).ok()?;
    let digest = URL_SAFE_NO_PAD.decode(digest_of(&canonical)).ok()?;
    Some(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Whether the bundle is accepted. An accepted one is verified again with the clock a second
/// back, and with rules a second newer in force.
fn check(data: &[u8]) -> bool {
    let second = TimeDelta::seconds(1);
    let (now, in_force) = (time(NOW), time(IN_FORCE));
    let accepted = accepts(data, now, in_force);
    if accepted {
        accepts(data, now - second, in_force);
        accepts(data, now, in_force + second);
    }
    accepted
}

fn accepts(data: &[u8], now: DateTime<Utc>, in_force_since: DateTime<Utc>) -> bool {
    let Some((&flags, text)) = data.split_first() else {
        return false;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return false;
    };
    let mut lines = text.splitn(3, '\n');
    let (Some(header), Some(manifest), Some(content)) = (lines.next(), lines.next(), lines.next())
    else {
        return false;
    };
    let Ok(content) = serde_json::from_str::<Value>(content) else {
        return false;
    };
    let hash = hash(&content);
    let manifest = manifest.replace("#hash", hash.as_deref().unwrap_or_default());
    let genuine = flags & 1 != 0;
    let in_force = (flags & 2 != 0).then(|| RulesetManifest {
        bundle_version: "in-force".to_owned(),
        effective_date: in_force_since,
        act_citations: Vec::new(),
        schema_versions: Default::default(),
        content_sha256: String::new(),
    });
    let bundle = SignedBundle {
        manifest_jws: format!(
            "{}.{}.c2ln",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(&manifest)
        ),
        content,
    };
    let policy = AcceptancePolicy {
        now,
        in_force: in_force.as_ref(),
    };
    let Ok(accepted) = verify_bundle(&bundle, &PINNED, &Answer(genuine), &policy) else {
        return false;
    };

    assert!(genuine, "accepted without a valid signature");
    let header: Value = serde_json::from_str(header).expect("an accepted header is JSON");
    assert_eq!(
        header["alg"], PINNED.alg,
        "accepted under another algorithm"
    );
    let manifest: Value = serde_json::from_str(&manifest).expect("an accepted manifest is JSON");
    assert_eq!(
        manifest["contentSha256"].as_str(),
        hash.as_deref(),
        "accepted with other content"
    );
    let effective: DateTime<Utc> = manifest["effectiveDate"]
        .as_str()
        .and_then(|date| date.parse().ok())
        .expect("an accepted bundle has an effective date");
    assert!(effective <= now, "accepted before it takes effect");
    assert!(
        in_force.is_none() || effective >= in_force_since,
        "accepted in place of newer rules"
    );
    assert_eq!(accepted.content(), &bundle.content);
    assert_eq!(accepted.provenance(), RulesetProvenance::Verified);
    true
}

fuzz_target!(|data: &[u8]| {
    LazyLock::force(&ACCEPTED);
    check(data);
});
