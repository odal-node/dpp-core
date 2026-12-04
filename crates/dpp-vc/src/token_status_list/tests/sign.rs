//! Signing a Status List Token, and reading it back with the check a verifier makes.

use std::time::Duration;

use chrono::{DateTime, TimeZone, Utc};
use serde_json::{Value, json};

use dpp_crypto::jws::KeyAlgorithm;
use dpp_crypto::keystore::{KeyBackend, MemoryKeyStore};

use super::super::{
    MAX_DECODED_BYTES, Status, StatusListIssuance, StatusListToken, TYP, TokenStatusList,
    TokenStatusListError, sign_status_list_token,
};
use super::common::{EXPIRES_AT, ISSUED_AT, URI, list, now, reference};
use super::draft_vectors::vectors;
use crate::common::jwt::jwt_part;
use crate::test_support::EVERY_ALGORITHM;

const KEY_ID: &str = "status-issuer";

/// A store with one key of `algorithm`.
fn store(algorithm: KeyAlgorithm) -> MemoryKeyStore {
    let store = MemoryKeyStore::new();
    store
        .generate_key_with(KEY_ID, algorithm)
        .expect("generate key");
    store
}

/// The claims of the draft's example token (section 5.1): `exp` and `ttl` both set.
fn issuance() -> StatusListIssuance<'static> {
    StatusListIssuance {
        uri: URI,
        issued_at: ISSUED_AT,
        expires_at: Some(EXPIRES_AT),
        ttl: Some(Duration::from_secs(43_200)),
    }
}

/// A token for `list` under `issuance`, signed by the key of `store`, and the
/// verifier's reading of it at [`now`].
fn signed_and_read(
    store: &MemoryKeyStore,
    list: &TokenStatusList,
    issuance: &StatusListIssuance<'_>,
) -> (String, Result<StatusListToken, TokenStatusListError>) {
    let token = sign_status_list_token(store, KEY_ID, list, issuance).expect("signs");
    let key = store.load_key(KEY_ID).expect("a key").public_key();
    let read = StatusListToken::verify(&token, &key, now());
    (token, read)
}

fn at(seconds: i64) -> DateTime<Utc> {
    Utc.timestamp_opt(seconds, 0).unwrap()
}

/// Every entry of a list of every width reads as it was set, under every algorithm.
/// Values run through everything a width holds, the unregistered ones included, and
/// are compared with what `Status::from_value` says of each, so a width that wrote
/// its neighbour's bits shows.
#[test]
fn a_signed_token_reads_back_each_entry_for_every_width_and_algorithm() {
    for algorithm in EVERY_ALGORITHM {
        let store = store(algorithm);
        for bits in [1u8, 2, 4, 8] {
            let mut list = TokenStatusList::new(bits, 64).unwrap();
            let values: Vec<u8> = (0..64u64)
                .map(|idx| u8::try_from((idx * 7 + u64::from(bits)) % (1 << bits)).unwrap())
                .collect();
            for (idx, value) in (0u64..).zip(&values) {
                list.set(idx, *value).unwrap();
            }
            let (_, read) = signed_and_read(&store, &list, &issuance());
            let token = read.unwrap_or_else(|e| panic!("{algorithm:?} {bits}: {e}"));
            for (idx, value) in (0u64..).zip(&values) {
                assert_eq!(
                    token.status(&reference(idx), now()),
                    Status::from_value(*value),
                    "{algorithm:?}, {bits} bits, entry {idx}"
                );
            }
            assert_eq!(
                token.status(&reference(64), now()),
                Err(TokenStatusListError::IndexOutOfBounds {
                    idx: 64,
                    entries: 64
                })
            );
        }
    }
}

/// The header is `typ`, `alg` and `kid` and nothing else, and the claims are the ones
/// section 5.1 names, with `exp` and `ttl` only where they were set.
#[test]
fn the_header_and_claims_are_those_of_section_5_1() {
    // Written out, and not asked of the key, so the header is held to the JOSE names.
    let names = ["EdDSA", "ES256", "ES384", "ES512"];
    for (algorithm, name) in EVERY_ALGORITHM.into_iter().zip(names) {
        let store = store(algorithm);
        let key = store.load_key(KEY_ID).unwrap().public_key();
        let list = list();

        let (token, _) = signed_and_read(&store, &list, &issuance());
        let header = Value::Object(jwt_part(&token, 0).expect("a header"));
        assert_eq!(
            header,
            json!({
                "alg": name,
                "kid": key.thumbprint_uri(),
                "typ": TYP,
            }),
            "{algorithm:?}"
        );
        let claims = Value::Object(jwt_part(&token, 1).expect("claims"));
        assert_eq!(
            claims,
            json!({
                "sub": URI,
                "iat": ISSUED_AT,
                "exp": EXPIRES_AT,
                "ttl": 43_200,
                "status_list": { "bits": 2, "lst": list.encode().unwrap() },
            }),
            "{algorithm:?}"
        );

        let bare = StatusListIssuance {
            expires_at: None,
            ttl: None,
            ..issuance()
        };
        let (token, _) = signed_and_read(&store, &list, &bare);
        let claims = jwt_part(&token, 1).expect("claims");
        let mut names: Vec<&str> = claims.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, ["iat", "status_list", "sub"], "{algorithm:?}");
    }
}

/// `ttl` is a JSON number of seconds, written as one: a whole number of seconds has
/// no fraction, and a fraction survives.
#[test]
fn ttl_is_written_as_seconds_and_read_back() {
    let store = store(KeyAlgorithm::Ed25519);
    for ttl in [
        Duration::from_secs(43_200),
        Duration::from_secs(1),
        Duration::from_millis(500),
    ] {
        let issuance = StatusListIssuance {
            ttl: Some(ttl),
            ..issuance()
        };
        let (token, read) = signed_and_read(&store, &list(), &issuance);
        assert_eq!(read.expect("verifies").ttl(), Some(ttl));
        let payload = token.split('.').nth(1).unwrap();
        let payload =
            base64::Engine::decode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, payload)
                .unwrap();
        let payload = String::from_utf8(payload).unwrap();
        assert!(
            payload.contains(&format!("\"ttl\":{}", ttl.as_secs_f64())),
            "{payload}"
        );
    }
}

#[test]
fn a_token_with_no_exp_and_no_ttl_has_neither() {
    let store = store(KeyAlgorithm::EcdsaP256);
    let bare = StatusListIssuance {
        expires_at: None,
        ttl: None,
        ..issuance()
    };
    let (_, read) = signed_and_read(&store, &list(), &bare);
    let token = read.expect("verifies");
    assert_eq!(token.ttl(), None);
    assert_eq!(
        token.status(&reference(1), at(4_000_000_000)),
        Ok(Status::Revoked)
    );
}

/// `exp` is the instant from which `verify` refuses the token, and a token that was
/// verified and is kept stops answering at it.
#[test]
fn a_signed_token_is_refused_from_its_exp() {
    let store = store(KeyAlgorithm::Ed25519);
    let key = store.load_key(KEY_ID).unwrap().public_key();
    let expires_at = now().timestamp() + 100;
    let issuance = StatusListIssuance {
        expires_at: Some(expires_at),
        ..issuance()
    };
    let (token, read) = signed_and_read(&store, &list(), &issuance);
    let kept = read.expect("verifies before its exp");

    assert!(StatusListToken::verify(&token, &key, at(expires_at - 1)).is_ok());
    assert_eq!(
        StatusListToken::verify(&token, &key, at(expires_at)).err(),
        Some(TokenStatusListError::Expired)
    );
    assert_eq!(
        StatusListToken::verify(&token, &key, at(expires_at + 1)).err(),
        Some(TokenStatusListError::Expired)
    );
    assert_eq!(
        kept.status(&reference(1), at(expires_at - 1)),
        Ok(Status::Revoked)
    );
    assert_eq!(
        kept.status(&reference(1), at(expires_at)),
        Err(TokenStatusListError::Expired)
    );
}

/// Same key, same input, same token, for a scheme whose signature is deterministic:
/// nothing reads a clock or draws a salt.
#[test]
fn the_same_input_gives_the_same_token() {
    let store = store(KeyAlgorithm::Ed25519);
    let sign = || sign_status_list_token(&store, KEY_ID, &list(), &issuance()).unwrap();
    assert_eq!(sign(), sign());
}

/// A token is for its `uri`, and a signature by another key is not this key's.
#[test]
fn a_signed_token_answers_only_for_its_uri_and_its_key() {
    let store = store(KeyAlgorithm::Ed25519);
    let other = self::store(KeyAlgorithm::Ed25519);
    let (token, read) = signed_and_read(&store, &list(), &issuance());
    let mut elsewhere = reference(0);
    elsewhere.uri = "https://example.com/statuslists/2".to_owned();
    assert!(matches!(
        read.unwrap().status(&elsewhere, now()),
        Err(TokenStatusListError::SubjectMismatch { .. })
    ));
    let other_key = other.load_key(KEY_ID).unwrap().public_key();
    assert_eq!(
        StatusListToken::verify(&token, &other_key, now()).err(),
        Some(TokenStatusListError::BadSignature)
    );
}

/// Section 4.2's list of sixteen entries, signed here under the draft's own claims
/// and read back, gives the statuses the draft prints for it.
#[test]
fn the_drafts_example_list_signed_here_reads_back_as_the_draft_lists() {
    let drafts = [1u8, 0, 0, 1, 1, 1, 0, 1, 1, 1, 0, 0, 0, 1, 0, 1];
    let list = TokenStatusList::from_encoded(1, "eNrbuRgAAhcBXQ").expect("the draft's lst");
    let store = store(KeyAlgorithm::EcdsaP256);
    let (_, read) = signed_and_read(&store, &list, &issuance());
    let token = read.expect("verifies");
    for (idx, value) in (0u64..).zip(drafts) {
        assert_eq!(
            token.status(&reference(idx), now()),
            Status::from_value(value),
            "entry {idx}"
        );
    }
    assert_eq!(token.ttl(), Some(Duration::from_secs(43_200)));
}

/// The four lists of Appendix C, each of 2^20 entries, signed here and read back: every
/// entry the draft lists has the value it gives.
#[test]
fn the_drafts_appendix_c_lists_signed_here_read_back_as_the_draft_lists() {
    let store = store(KeyAlgorithm::Ed25519);
    for vector in vectors() {
        let list =
            TokenStatusList::from_encoded(vector.bits, &vector.lst).expect("the draft's list");
        let (_, read) = signed_and_read(&store, &list, &issuance());
        let token = read.unwrap_or_else(|e| panic!("{}: {e}", vector.name));
        for (idx, value) in &vector.statuses {
            assert_eq!(
                token.status(&reference(*idx), now()),
                Status::from_value(*value),
                "{} entry {idx}",
                vector.name
            );
        }
        assert_eq!(
            token.status(&reference(1 << 20), now()),
            Err(TokenStatusListError::IndexOutOfBounds {
                idx: 1 << 20,
                entries: 1 << 20
            }),
            "{}",
            vector.name
        );
    }
}

/// A list of the largest size a constructor accepts signs, and the token reads back
/// its last entry: the signer and the verifier share one budget.
#[test]
fn a_list_of_the_largest_size_accepted_signs_and_reads_back() {
    let store = store(KeyAlgorithm::Ed25519);
    let mut list = TokenStatusList::from_bytes(8, vec![0; MAX_DECODED_BYTES]).unwrap();
    let last = list.entries() - 1;
    list.set(last, 1).unwrap();
    let (_, read) = signed_and_read(&store, &list, &issuance());
    let token = read.expect("verifies");
    assert_eq!(token.status(&reference(last), now()), Status::from_value(1));
}

/// What a caller gets wrong is refused before anything is signed, and a token the
/// verifier would refuse is not handed out.
#[test]
fn what_could_not_be_verified_is_not_signed() {
    let store = store(KeyAlgorithm::Ed25519);
    let sign = |issuance: StatusListIssuance<'_>| {
        sign_status_list_token(&store, KEY_ID, &list(), &issuance).err()
    };

    assert_eq!(
        sign(StatusListIssuance {
            uri: "",
            ..issuance()
        }),
        Some(TokenStatusListError::BadClaim("sub"))
    );
    for expires_at in [ISSUED_AT, ISSUED_AT - 1] {
        assert_eq!(
            sign(StatusListIssuance {
                expires_at: Some(expires_at),
                ..issuance()
            }),
            Some(TokenStatusListError::EmptyValidityWindow),
            "exp {expires_at}"
        );
    }
    assert_eq!(
        sign(StatusListIssuance {
            ttl: Some(Duration::ZERO),
            ..issuance()
        }),
        Some(TokenStatusListError::BadClaim("ttl"))
    );
    // The smallest exp that is after iat.
    assert_eq!(
        sign(StatusListIssuance {
            expires_at: Some(ISSUED_AT + 1),
            ..issuance()
        }),
        None
    );
}

#[test]
fn a_key_that_is_not_in_the_store_is_a_signing_error() {
    let store = store(KeyAlgorithm::Ed25519);
    assert!(matches!(
        sign_status_list_token(&store, "nobody", &list(), &issuance()),
        Err(TokenStatusListError::Signing(_))
    ));
}
