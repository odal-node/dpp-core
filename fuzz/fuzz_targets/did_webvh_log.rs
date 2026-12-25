#![no_main]
//! Fuzz the reader of `did:webvh` histories. The DID, the log and the token all come
//! from somebody else as untrusted text. Property: reading the log and looking up a
//! key never panic, and a log that is accepted has a version for the DID asked for,
//! versions whose times only grow, and no key for a DID it never had.

use chrono::{DateTime, Utc};
use dpp_vc::DidWebvhHistory;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The DID is every byte before the first line break, the token every byte before
    // the second, and the log is the rest.
    let Ok(text) = std::str::from_utf8(data) else { return };
    let mut parts = text.splitn(3, '\n');
    let (Some(did), Some(jws), Some(log)) = (parts.next(), parts.next(), parts.next()) else {
        return;
    };
    let now: DateTime<Utc> = "2026-12-24T12:00:00Z".parse().expect("a time");
    let Ok(history) = DidWebvhHistory::read(did, log, now) else { return };

    let versions = history.versions();
    assert!(versions.iter().any(|version| version.did() == did));
    assert!(versions.is_sorted_by(|a, b| a.version_time < b.version_time));
    let named = dpp_crypto::jws::extract_kid_from_jws(jws);
    let named = named.as_deref().and_then(|kid| kid.split_once('#'));
    if history.resolve_verification_key(jws).is_some() {
        let (named, _) = named.expect("a key was found for a token that names none");
        assert!(versions.iter().any(|version| version.did() == named));
    }
});
