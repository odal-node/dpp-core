//! A real SD-JWT VC for every product group, for an independent SD-JWT library to
//! read, and the credentials that library issues, for `dpp_vc` to verify.
//!
//! # Why this exists
//!
//! `dpp-crypto`'s oracle corpus judges the SD-JWT mechanism on claim trees built
//! for the purpose. A passport is not one of those. This issues the credential
//! `dpp_vc::sd_jwt_vc::issue` would issue for each product group in the catalog,
//! from that group's schema-compat fixture and the disclosure classes of its
//! current schema version, so the concealment the access policy asks for is what
//! the other implementation reads.
//!
//! Judged at **RFC 9901 level only**. The credential profile is an Internet-Draft,
//! and this workspace claims no conformance to it, so nothing here is evidence of
//! any. The one profile check made is the `kid`, and that is RFC 7638 and RFC 9278.
//!
//! # What the other implementation checks
//!
//! `.github/oracle/sdjwt/credentials.mjs` reads the corpus. For the credential as
//! issued, it must arrive at the passport that went in without its signatures, under
//! `passport`, plus the four claims the issuer adds at the root (`iss`, `vct`, `iat`, `exp`). For the
//! presentations built from it, it must agree with this crate. The signature is
//! checked there with Node's `crypto`, and the `kid` is recomputed from the public
//! key.
//!
//! Each group also has a credential bound to a Holder's key, presented with a Key
//! Binding JWT and carrying the `challenge` it answers: the libraries read it with
//! Key Binding required, held to that nonce, audience and instant. One of those
//! tokens is also handed to a reader that asks for no Key Binding, which this crate
//! refuses (RFC 9901 clause 4).
//!
//! # The other direction
//!
//! `CHECK_SDJWT_VC_ORACLE_ISSUED` names a file of credentials the other library
//! issued, with a `typ` of `dc+sd-jwt`, a `vct`, a validity window, for a bound
//! one the `challenge` it answers, and what the library makes of each.
//! `dpp_vc::sd_jwt_vc::verify` has to reach the same verdict and the same claims,
//! with Key Binding required wherever a case carries a challenge.
//!
//! # Running
//!
//! ```text
//! EMIT_SDJWT_VC_CORPUS=1 cargo test -p dpp-tests --test sdjwt_vc_oracle_corpus
//! CHECK_SDJWT_VC_ORACLE_ISSUED=target/sdjwt-oracle/issued-vc.json \
//!   cargo test -p dpp-tests --test sdjwt_vc_oracle_corpus -- --include-ignored
//! ```
//!
//! Without the variables the first test still runs and still checks that the
//! corpus is complete and reads back, so an ordinary `just check` gets that
//! coverage without producing files. The test of the other direction is ignored
//! there, and fails when it is run without its variable.

use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use chrono::{DateTime, TimeZone, Utc};
use dpp_crypto::keystore::{KeyEntry, KeyStore};
use dpp_crypto::sd_jwt::{KeyBinding, KeyBindingPolicy, SdJwt, holder_key_confirmation};
use dpp_domain::access::ProductGroupAccessPolicy;
use dpp_domain::{PASSPORT_PROOF_FIELDS, ProductGroup, ProductGroupCatalog};
use dpp_tests::fixtures::{
    passport_with, schema_compat_fixture as fixture_for, schema_for,
    with_restricted_envelope_members, with_restricted_members,
};
use dpp_vc::jose::VerifyOptions;
use dpp_vc::sd_jwt_vc::{Issuance, PASSPORT_CLAIM, SdJwtVcError, issue, vct_for, verify};
use serde_json::{Map, Number, Value, json};

const ISSUER: &str = "https://passports.operator.example";
const KEY_ID: &str = "issuer";
const HOLDER_KEY_ID: &str = "holder";
/// A fixed instant, so nothing here depends on the wall clock.
const ISSUED_AT: i64 = 1_789_000_000;
/// How many Disclosures are presented one at a time per credential.
const ONE_AT_A_TIME: usize = 12;
/// The Verifier a bound presentation is made for.
const AUDIENCE: &str = "https://verifier.example";
/// How far from the instant a Key Binding JWT's `iat` may be, in seconds.
const WINDOW: u32 = 300;

fn now() -> DateTime<Utc> {
    Utc.timestamp_opt(ISSUED_AT + 60, 0).unwrap()
}

/// The challenge a bound presentation answers, as the corpus files carry it.
fn challenge(nonce: &str) -> Value {
    json!({ "aud": AUDIENCE, "nonce": nonce, "now": ISSUED_AT + 60, "window": WINDOW })
}

/// The policy a case's `challenge` stands for: the nonce and audience, and an
/// `iat` within the window either side of the instant.
fn policy_of(challenge: &Value) -> Option<KeyBindingPolicy> {
    let window = u32::try_from(challenge["window"].as_u64()?).ok()?;
    Some(KeyBindingPolicy {
        audience: challenge["aud"].as_str()?.to_owned(),
        nonce: challenge["nonce"].as_str()?.to_owned(),
        now: challenge["now"].as_i64()?,
        max_age: window,
        leeway: window,
    })
}

struct Issuer {
    store: KeyStore,
    path: PathBuf,
    public_key_b64: String,
    kid: String,
    /// The Holder the bound credentials name. Kept in the Issuer's store only
    /// because it is a test: an Issuer never holds a Holder's private key.
    holder: KeyEntry,
}

impl Issuer {
    fn new() -> Self {
        // Cargo's scratch directory for integration tests, inside `target`, and
        // not the system temporary directory, which other users share.
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "test-sdjwt-vc-corpus-{}.json",
            uuid::Uuid::now_v7()
        ));
        // A new passphrase per run, for a store that lives for one test.
        let passphrase = uuid::Uuid::now_v7().to_string();
        let store = KeyStore::create(&path, &passphrase).expect("open the keystore");
        store.generate_key(KEY_ID).expect("generate the key");
        let info = store
            .public_key(KEY_ID)
            .expect("the key was just generated");
        let raw = hex::decode(&info.verifying_key_hex).expect("a hex key");
        let holder = store
            .generate_key(HOLDER_KEY_ID)
            .expect("generate the Holder's key");
        Self {
            public_key_b64: B64.encode(raw),
            kid: info.thumbprint_uri().expect("a thumbprint"),
            store,
            path,
            holder,
        }
    }

    fn jwk(&self) -> Value {
        json!({ "kty": "OKP", "crv": "Ed25519", "x": self.public_key_b64 })
    }
}

impl Drop for Issuer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// What `dpp_vc` makes of a token under a Key Binding policy, or none: accepted
/// with these claims, or refused.
fn verdict(token: &str, issuer: &Issuer, vct: &str, policy: Option<&KeyBindingPolicy>) -> Value {
    match verify_under(token, &issuer.public_key_b64, vct, now(), policy) {
        Ok(claims) => json!({ "accepts": true, "payload": claims }),
        Err(e) => json!({ "accepts": false, "error": format!("{e:?}") }),
    }
}

/// The claims a credential issued from `passport` must reveal in full: the
/// passport without its signatures, under [`PASSPORT_CLAIM`], and the claims the
/// issuer sets: `iss`, `vct`, `iat`, `exp`, and `cnf` when it names a Holder.
fn full_disclosure_of(passport: &Value, vct: &str, cnf: Option<Value>) -> Value {
    let mut claims = Map::new();
    claims.insert("iss".to_owned(), json!(ISSUER));
    claims.insert("vct".to_owned(), json!(vct));
    claims.insert("iat".to_owned(), json!(ISSUED_AT));
    claims.insert("exp".to_owned(), json!(ISSUED_AT + 31_536_000));
    if let Some(cnf) = cnf {
        claims.insert("cnf".to_owned(), cnf);
    }
    let mut passport = passport.clone();
    if let Some(members) = passport.as_object_mut() {
        members.retain(|name, _| !PASSPORT_PROOF_FIELDS.contains(&name.as_str()));
        members.remove("lintResult");
    }
    claims.insert(PASSPORT_CLAIM.to_owned(), passport);
    Value::Object(claims)
}

/// An Ed25519 key given as base64url, the shape the corpus files use. `None`
/// when it is not one.
fn ed25519_key(public_key_b64: &str) -> Option<dpp_crypto::jws::PublicKey> {
    let raw = B64.decode(public_key_b64).ok()?;
    dpp_crypto::jws::PublicKey::from_bytes(dpp_crypto::jws::KeyAlgorithm::Ed25519, &raw).ok()
}

/// [`verify`] under a key given as base64url. A key that does not decode is
/// refused as a bad signature, the same verdict `verify` gives a key that does
/// not verify the token.
fn verify_under(
    token: &str,
    public_key_b64: &str,
    vct: &str,
    now: DateTime<Utc>,
    policy: Option<&KeyBindingPolicy>,
) -> Result<Map<String, Value>, SdJwtVcError> {
    match ed25519_key(public_key_b64) {
        Some(key) => verify(token, &key, vct, now, policy, VerifyOptions::new()),
        None => Err(SdJwtVcError::BadSignature),
    }
}

/// A credential for `passport`, bound to the Holder when `bound`.
fn issue_for(
    issuer: &Issuer,
    passport: &Value,
    policy: &ProductGroupAccessPolicy,
    vct: &str,
    bound: bool,
) -> SdJwt {
    let holder = issuer.holder.public_key();
    issue(
        &issuer.store,
        KEY_ID,
        passport,
        policy,
        &Issuance {
            issuer: ISSUER,
            vct,
            issued_at: ISSUED_AT,
            expires_at: Some(ISSUED_AT + 31_536_000),
            not_before: None,
            holder_key: bound.then_some(&holder),
            status: None,
        },
    )
    .unwrap_or_else(|e| panic!("issuing a credential for {vct}: {e:?}"))
}

fn corpus(issuer: &Issuer) -> Vec<Value> {
    let mut cases = Vec::new();
    for descriptor in ProductGroupCatalog::new().all().iter() {
        let key = descriptor.key.as_str();
        let version = descriptor.current_schema_version.as_str();
        let group = ProductGroup::from_wire_tag(key);
        let passport = passport_with(&group, version, fixture_for(key, version));
        let policy = ProductGroupAccessPolicy::for_passport(key, version)
            .unwrap_or_else(|| panic!("no access policy for {key} {version}"));
        let vct = vct_for(group.clone(), version);

        let credential = issue_for(issuer, &passport, &policy, &vct, false);
        let digests: Vec<String> = credential
            .disclosures()
            .iter()
            .map(dpp_crypto::sd_jwt::Disclosure::digest)
            .collect();

        let mut presentations: Vec<(String, Vec<&str>)> = vec![
            (
                "issued".to_owned(),
                digests.iter().map(String::as_str).collect(),
            ),
            ("withheld".to_owned(), Vec::new()),
        ];
        for (n, digest) in digests.iter().take(ONE_AT_A_TIME).enumerate() {
            presentations.push((format!("only-{n}"), vec![digest.as_str()]));
        }

        for (name, reveal) in presentations {
            let token = credential
                .present(&reveal)
                .expect("each chosen Disclosure is referenced")
                .serialise();
            let id = format!("{key}/{version}/{name}");
            let mut case = json!({
                "id": id,
                "productGroup": key,
                "schemaVersion": version,
                "disclosures": reveal.len(),
                "token": token,
                "ours": verdict(&token, issuer, &vct, None),
            });
            if name == "issued" {
                case["expected"] = full_disclosure_of(&passport, &vct, None);
            }
            cases.push(case);
        }

        // Bound to the Holder, every Disclosure presented, with a Key Binding JWT
        // for one Verifier's challenge.
        let bound = issue_for(issuer, &passport, &policy, &vct, true);
        let every: Vec<String> = bound.disclosures().iter().map(|d| d.digest()).collect();
        let every: Vec<&str> = every.iter().map(String::as_str).collect();
        let nonce = format!("nonce-{key}");
        let binding = KeyBinding {
            audience: AUDIENCE.to_owned(),
            nonce: nonce.clone(),
            issued_at: ISSUED_AT + 60,
        };
        let token = bound
            .present_with_key_binding(&every, &binding, &issuer.holder)
            .expect("the Holder binds its presentation")
            .serialise();
        let challenge = challenge(&nonce);
        let cnf = holder_key_confirmation(&issuer.holder.public_key());
        cases.push(json!({
            "id": format!("{key}/{version}/bound"),
            "productGroup": key,
            "schemaVersion": version,
            "disclosures": every.len(),
            "token": token,
            "challenge": challenge,
            "ours": verdict(&token, issuer, &vct, policy_of(&challenge).as_ref()),
            "expected": full_disclosure_of(&passport, &vct, Some(cnf)),
        }));
        // The same token, to a reader that asks for no Key Binding.
        if key == "battery" {
            cases.push(json!({
                "id": format!("{key}/{version}/bound-to-a-reader-expecting-none"),
                "productGroup": key,
                "schemaVersion": version,
                "disclosures": every.len(),
                "token": token,
                "intended": "refuse",
                "clause": "RFC 9901 clause 4: a Verifier that expects an SD-JWT MUST find the last segment empty",
                "ours": verdict(&token, issuer, &vct, None),
            }));
        }

        // The same group with every restricted member its schema names, and with none:
        // the credentials of a product group share a shape, whatever the passport holds.
        // The fixtures above hold no restricted product group data, so these are the cases
        // that carry `_sd` arrays below the root, for both libraries to read.
        for (name, carry) in [("shape-full", true), ("shape-empty", false)] {
            let data = with_restricted_members(
                fixture_for(key, version),
                &schema_for(key, version),
                &policy,
                carry,
            );
            let mut shaped = passport_with(&group, version, data);
            with_restricted_envelope_members(&mut shaped, &policy, carry);
            let credential = issue_for(issuer, &shaped, &policy, &vct, false);
            let token = credential.serialise();
            cases.push(json!({
                "id": format!("{key}/{version}/{name}"),
                "productGroup": key,
                "schemaVersion": version,
                "disclosures": credential.disclosures().len(),
                "token": token,
                "ours": verdict(&token, issuer, &vct, None),
                "expected": full_disclosure_of(&shaped, &vct, None),
            }));
        }
    }
    cases
}

#[test]
fn every_product_group_has_a_credential_that_reads_back_to_its_passport() {
    let issuer = Issuer::new();
    let cases = corpus(&issuer);

    let mut wrong = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().unwrap_or("?");
        if case["intended"] == json!("refuse") {
            let unexpected = format!("{:?}", SdJwtVcError::UnexpectedKeyBinding);
            if case["ours"]["error"] != json!(unexpected) {
                wrong.push(format!(
                    "{id}: meant to be refused as {unexpected}, is {}",
                    case["ours"]
                ));
            }
        } else if case["ours"]["accepts"] != json!(true) {
            wrong.push(format!("{id}: refused: {}", case["ours"]["error"]));
        } else if let Some(expected) = case.get("expected")
            && let Some(at) = first_difference(&case["ours"]["payload"], expected, "")
        {
            wrong.push(format!(
                "{id}: the credential does not reveal the passport it was issued from, at {at}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));

    let catalog = ProductGroupCatalog::new();
    for descriptor in catalog.all().iter() {
        for kind in ["issued", "bound"] {
            let id = format!(
                "{}/{}/{kind}",
                descriptor.key, descriptor.current_schema_version
            );
            assert!(
                cases.iter().any(|c| c["id"] == json!(id)),
                "the corpus holds no {kind} credential for product group '{}'",
                descriptor.key
            );
        }
    }

    // A credential that conceals nothing proves nothing about concealment, and the
    // classes are the point. Withholding every Disclosure must change what is
    // revealed, for most groups: a group with nothing to hide is the exception.
    let payload = |id: &str| {
        cases
            .iter()
            .find(|c| c["id"] == json!(id))
            .map(|c| c["ours"]["payload"].clone())
    };
    let concealing = catalog
        .all()
        .iter()
        .filter(|d| {
            let stem = format!("{}/{}", d.key, d.current_schema_version);
            payload(&format!("{stem}/issued")) != payload(&format!("{stem}/withheld"))
        })
        .count();
    assert!(
        concealing >= catalog.all().len() / 2,
        "only {concealing} of {} credentials conceal anything",
        catalog.all().len()
    );

    if std::env::var_os("EMIT_SDJWT_VC_CORPUS").is_none() {
        return;
    }
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sdjwt-oracle");
    std::fs::create_dir_all(&dir).expect("create the oracle output directory");
    let body = json!({
        "issuerJwk": issuer.jwk(),
        "kid": issuer.kid,
        "currentDate": ISSUED_AT + 60,
        "cases": cases,
    });
    std::fs::write(
        dir.join("credentials.json"),
        serde_json::to_string(&body).expect("serialises"),
    )
    .expect("write the corpus");
    eprintln!("wrote {} credentials to {}", cases.len(), dir.display());
}

/// The root of every credential holds the claims the issuer set and nothing a
/// passport put there.
///
/// A passport has a lifecycle `status`, and at the root of an SD-JWT VC that name
/// is the reference to a Token Status List. Before the passport had a claim of its
/// own, every credential in this corpus carried `"status": "draft"` in the clear,
/// where a Verifier is told to check it. Held over both readings of each token: the
/// claims as signed, before any Disclosure is processed, and the claims `verify`
/// returns.
#[test]
fn no_credential_carries_a_claim_at_its_root_that_the_issuer_did_not_set() {
    let issuer = Issuer::new();
    let cases = corpus(&issuer);
    let set_by_the_issuer = ["iss", "vct", "iat", "exp", "cnf", PASSPORT_CLAIM];

    let mut stray = Vec::new();
    for case in &cases {
        let id = case["id"].as_str().unwrap_or("?");
        let jwt = SdJwt::parse(case["token"].as_str().expect("a token"))
            .unwrap_or_else(|e| panic!("{id}: the corpus holds an unreadable token: {e:?}"))
            .jwt()
            .to_owned();
        let signed: Value = serde_json::from_slice(
            &B64.decode(jwt.split('.').nth(1).expect("a compact JWS"))
                .expect("base64url"),
        )
        .expect("a JSON payload");
        for (reading, claims) in [
            ("signed", signed.as_object()),
            ("verified", case["ours"]["payload"].as_object()),
        ] {
            let Some(claims) = claims else { continue };
            for name in claims.keys() {
                // `_sd_alg` is the mechanism's, and it is only in the signed reading.
                let mechanism = reading == "signed" && name == "_sd_alg";
                if !mechanism && !set_by_the_issuer.contains(&name.as_str()) {
                    stray.push(format!("{id}: '{name}' at the root, as {reading}"));
                }
            }
        }
    }
    assert!(
        stray.is_empty(),
        "{}",
        stray.join(
            "
"
        )
    );

    // Every passport in the corpus has a `status`, and none of them is the
    // credential's: the check above is only worth its name while the name is there.
    for case in cases.iter().filter(|c| c["expected"].is_object()) {
        let id = case["id"].as_str().unwrap_or("?");
        let claims = case["ours"]["payload"].as_object().expect("accepted");
        assert!(
            claims[PASSPORT_CLAIM]["status"].is_string(),
            "{id}: the passport has lost its status, so the collision this test guards is untested"
        );
    }
}

/// Every way `file` disagrees with `dpp_vc::sd_jwt_vc::verify`.
///
/// `file` is `{ "publicKey": <base64url raw Ed25519 key>, "now": <seconds>,
/// "cases": [...] }`, and a case is `{ "id", "token", "vct", "verdict": "accept" |
/// "refuse", "expected"?, "challenge"? }`. A case with a `challenge` is verified
/// with Key Binding required, held to it.
fn disagreements(file: &Value) -> Vec<String> {
    let key = file["publicKey"].as_str().expect("the file names its key");
    let now = Utc
        .timestamp_opt(file["now"].as_i64().expect("the file names a time"), 0)
        .unwrap();
    let mut out = Vec::new();
    for case in file["cases"].as_array().expect("the file holds cases") {
        let id = case["id"].as_str().unwrap_or("?");
        let token = case["token"].as_str().expect("a case has a token");
        let vct = case["vct"]
            .as_str()
            .expect("a case names the vct it expects");
        let policy = case.get("challenge").map(|c| {
            policy_of(c)
                .unwrap_or_else(|| panic!("{id}: a challenge needs aud, nonce, now and window"))
        });
        match (
            case["verdict"].as_str(),
            verify_under(token, key, vct, now, policy.as_ref()),
        ) {
            (Some("accept"), Ok(claims)) => {
                // `expected` is optional in the file: a case without it is judged
                // on its verdict alone.
                if let Some(expected) = case.get("expected")
                    && let Some(at) = first_difference(&Value::Object(claims), expected, "")
                {
                    out.push(format!(
                        "{id}: reads differently from the other implementation, at {at}"
                    ));
                }
            }
            (Some("accept"), Err(why)) => {
                out.push(format!(
                    "{id}: refused a credential the other issued: {why:?}"
                ));
            }
            (Some("refuse"), Ok(_)) => {
                out.push(format!("{id}: accepted a credential that must be refused"));
            }
            (Some("refuse"), Err(_)) => {}
            (other, _) => out.push(format!("{id}: unknown verdict {other:?}")),
        }
    }
    out
}

#[test]
#[ignore = "reads what another implementation issued, from the file CHECK_SDJWT_VC_ORACLE_ISSUED names"]
fn what_an_independent_implementation_issued_verifies_here() {
    let given = std::env::var_os("CHECK_SDJWT_VC_ORACLE_ISSUED")
        .expect("CHECK_SDJWT_VC_ORACLE_ISSUED names the file");
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(given);
    let text =
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    let file: Value = serde_json::from_str(&text).expect("the file is JSON");

    let count = file["cases"].as_array().map_or(0, Vec::len);
    assert!(count >= 10, "only {count} credentials to verify");
    let found = disagreements(&file);
    assert!(
        found.is_empty(),
        "{} of {count} credentials issued by an independent implementation do not verify \
         the way it says:\n{}",
        found.len(),
        found.join("\n")
    );
    eprintln!("verified {count} credentials issued by an independent implementation");
}

#[test]
fn the_verify_check_fails_on_a_mismatch() {
    let issuer = Issuer::new();
    let group = ProductGroup::from_wire_tag("battery");
    let version = "2.6.0";
    let passport = passport_with(&group, version, fixture_for("battery", version));
    let policy = ProductGroupAccessPolicy::for_passport("battery", version).expect("a policy");
    let vct = vct_for(group, version);
    let credential = issue_for(&issuer, &passport, &policy, &vct, false);
    let token: String = credential.serialise();
    let expected = full_disclosure_of(&passport, &vct, None);

    let file = |verdict: &str, vct: &str, expected: &Value| {
        json!({
            "publicKey": issuer.public_key_b64,
            "now": ISSUED_AT + 60,
            "cases": [{ "id": "case", "verdict": verdict, "token": token, "vct": vct, "expected": expected }]
        })
    };

    // A bound credential, presented for one challenge: read under it, and refused
    // under another, or when it carries none.
    let bound = issue_for(&issuer, &passport, &policy, &vct, true);
    let (nonce, another) = (
        uuid::Uuid::now_v7().to_string(),
        uuid::Uuid::now_v7().to_string(),
    );
    let binding = KeyBinding {
        audience: AUDIENCE.to_owned(),
        nonce: nonce.clone(),
        issued_at: ISSUED_AT + 60,
    };
    let bound_token = bound
        .present_with_key_binding(&[], &binding, &issuer.holder)
        .expect("binds")
        .serialise();
    let bound_file = |verdict: &str, challenge: Option<Value>| {
        let mut case =
            json!({ "id": "bound", "verdict": verdict, "token": bound_token, "vct": vct });
        if let Some(challenge) = challenge {
            case["challenge"] = challenge;
        }
        json!({ "publicKey": issuer.public_key_b64, "now": ISSUED_AT + 60, "cases": [case] })
    };
    assert!(disagreements(&bound_file("accept", Some(challenge(&nonce)))).is_empty());
    assert_eq!(
        disagreements(&bound_file("accept", Some(challenge(&another)))).len(),
        1,
        "a bound credential read under the wrong challenge must be reported"
    );
    assert_eq!(
        disagreements(&bound_file("accept", None)).len(),
        1,
        "a bound credential read with no Key Binding asked for must be reported"
    );
    assert!(disagreements(&file("accept", &vct, &expected)).is_empty());
    assert_eq!(
        disagreements(&file("accept", &vct, &json!({}))).len(),
        1,
        "a wrong expectation must be reported"
    );
    assert_eq!(
        disagreements(&file("refuse", &vct, &expected)).len(),
        1,
        "a credential claimed unreadable that reads fine must be reported"
    );
    assert_eq!(
        disagreements(&file("accept", "tag:elsewhere:vct", &expected)).len(),
        1,
        "a credential for another type must be reported"
    );
    // The parse is the first step; a sanity check that the token is one.
    assert!(SdJwt::parse(&token).is_ok());
}

/// Past 2^53 a double cannot tell two integers apart, so the comparison that
/// forgives `12` against `12.0` must not forgive those.
#[test]
fn numbers_are_compared_exactly_where_a_double_cannot_hold_them() {
    let n = |text: &str| match serde_json::from_str::<Value>(text).expect("JSON") {
        Value::Number(number) => number,
        other => panic!("{text} is not a number: {other}"),
    };
    for (a, b) in [
        ("12", "12.0"),
        ("0", "-0.0"),
        ("9007199254740992", "9007199254740992.0"),
    ] {
        assert!(
            same_number(&n(a), &n(b)) && same_number(&n(b), &n(a)),
            "{a} and {b}"
        );
    }
    for (a, b) in [
        ("12", "12.5"),
        ("9007199254740993", "9007199254740992"),
        ("9007199254740993", "9007199254740992.0"),
        ("18446744073709551615", "18446744073709551616.0"),
    ] {
        assert!(
            !same_number(&n(a), &n(b)) && !same_number(&n(b), &n(a)),
            "{a} and {b}"
        );
    }
}

/// Whether two JSON numbers are one number.
///
/// `12.0` and `12` are: the issuer canonicalises numbers (RFC 8785), so a
/// whole-number float in a passport comes back whole. Two integers are compared
/// exactly and never through a double, because past 2^53 distinct integers share
/// one. An integer and a float agree only when the float is whole and no larger
/// than 2^53, where a double holds every integer exactly.
fn same_number(x: &Number, y: &Number) -> bool {
    /// 2^53.
    const EXACT_LIMIT: f64 = 9_007_199_254_740_992.0;
    let whole_float_is = |float: &Number, integer: &Number| {
        let Some(f) = float
            .as_f64()
            .filter(|f| f.fract() == 0.0 && f.abs() <= EXACT_LIMIT)
        else {
            return false;
        };
        // Digits, not a cast: `-0.0` is `0`, and everything else prints whole.
        let digits = if f == 0.0 {
            "0".to_owned()
        } else {
            format!("{f:.0}")
        };
        digits == integer.to_string()
    };
    x == y
        || (x.is_f64() && !y.is_f64() && whole_float_is(x, y))
        || (y.is_f64() && !x.is_f64() && whole_float_is(y, x))
}

/// Where two documents first differ, as a path, so a failure names the claim.
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for key in x.keys().chain(y.keys()) {
                let here = format!("{path}/{key}");
                match (x.get(key), y.get(key)) {
                    (Some(l), Some(r)) => {
                        if let Some(found) = first_difference(l, r, &here) {
                            return Some(found);
                        }
                    }
                    (Some(_), None) => return Some(format!("{here}: only in the first")),
                    (None, Some(_)) => return Some(format!("{here}: only in the second")),
                    (None, None) => {}
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (l, r))| first_difference(l, r, &format!("{path}/{i}"))),
        (Value::Number(x), Value::Number(y)) if same_number(x, y) => None,
        _ if a == b => None,
        _ => Some(format!("{path}: {a} against {b}")),
    }
}
