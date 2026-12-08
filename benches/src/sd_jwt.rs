//! SD-JWT (RFC 9901) and the SD-JWT VC profile built on it: concealing claims,
//! the wire format, and issuing and verifying a whole passport as a credential.
//!
//! Concealment draws a fresh salt per claim, so the cost is the hash and the
//! random draw together. Issuance walks the passport with its access policy and
//! then signs, so it is the heaviest single operation in this target.

use chrono::{TimeZone, Utc};
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use dpp_crypto::jws::signer::sign_typed_with;
use dpp_crypto::keystore::KeyEntry;
use dpp_crypto::sd_jwt::{Disclosure, SdJwt, build_payload, conceal, conceal_elements};
use dpp_domain::access::ProductGroupAccessPolicy;
use dpp_domain::{Passport, ProductGroup};
use dpp_vc::jose::VerifyOptions;
use dpp_vc::sd_jwt_vc::{Issuance, issue, vct_for, verify};
use serde_json::{Map, Value, json};

#[path = "fixtures.rs"]
mod fixtures;
use fixtures::{battery_passport, keystore};

const KEY_ID: &str = "bench";
const ISSUER: &str = "https://passports.operator.example";
const ISSUED_AT: i64 = 1_789_000_000;

/// A JSON object of `members` claims.
fn object_of(members: usize) -> Map<String, Value> {
    (0..members)
        .map(|i| (format!("claim-{i:03}"), json!({"value": i, "unit": "kg"})))
        .collect()
}

fn flat_object(members: usize) -> Map<String, Value> {
    (0..members)
        .map(|index| (format!("claim-{index:04}"), json!(index)))
        .collect()
}

fn nested_object(depth: usize) -> Value {
    let mut current = Value::Object(flat_object(20));
    for level in 1..depth {
        let mut parent = flat_object(19);
        parent.insert(format!("nested-{level}"), current);
        current = Value::Object(parent);
    }
    current
}

fn conceal_tree(value: &Value) -> (Value, Vec<Disclosure>) {
    let Value::Object(object) = value else {
        return (value.clone(), Vec::new());
    };

    let mut children = Map::new();
    let mut disclosures = Vec::new();
    for (name, value) in object {
        let (child, mut child_disclosures) = conceal_tree(value);
        children.insert(name.clone(), child);
        disclosures.append(&mut child_disclosures);
    }
    let (concealed, mut current) = conceal(&children, |_| true).expect("object conceals");
    disclosures.append(&mut current);
    (Value::Object(concealed), disclosures)
}

fn issue_unscoped(payload: &Value, key: &KeyEntry) -> SdJwt {
    let (concealed, disclosures) = conceal_tree(payload);
    let Value::Object(object) = concealed else {
        unreachable!("benchmark payloads are objects")
    };
    let jwt_payload = build_payload(object, !disclosures.is_empty());
    let jwt = sign_typed_with(key, &jwt_payload, KEY_ID, None, None).expect("sign fixture");
    SdJwt::new(jwt, disclosures)
}

/// Issuing unscoped SD-JWTs at increasing claim counts and nesting depths.
fn scaling(c: &mut Criterion) {
    let (store, _dir) = keystore(KEY_ID);
    let key = store.load_key(KEY_ID).expect("load signing key");

    let mut claims = c.benchmark_group("sd_jwt_conceal_by_claims");
    for count in [20_usize, 200, 1_000] {
        let payload = Value::Object(flat_object(count));
        let token = issue_unscoped(&payload, &key);
        assert_eq!(token.disclosures().len(), count);
        token
            .disclosed_payload()
            .expect("issued fixture disclosures reconstruct");
        claims.throughput(Throughput::Elements(count as u64));
        claims.bench_with_input(
            BenchmarkId::from_parameter(count),
            &payload,
            |b, payload| {
                b.iter(|| issue_unscoped(payload, &key));
            },
        );
    }
    claims.finish();

    let mut depth_group = c.benchmark_group("sd_jwt_conceal_by_depth");
    for depth in [1_usize, 4, 8] {
        let payload = nested_object(depth);
        let expected_claims = depth * 20;
        let token = issue_unscoped(&payload, &key);
        assert_eq!(token.disclosures().len(), expected_claims);
        token
            .disclosed_payload()
            .expect("nested fixture disclosures reconstruct");
        depth_group.throughput(Throughput::Elements(expected_claims as u64));
        depth_group.bench_with_input(
            BenchmarkId::from_parameter(depth),
            &payload,
            |b, payload| b.iter(|| issue_unscoped(payload, &key)),
        );
    }
    depth_group.finish();

    let payload = Value::Object(flat_object(1_000));
    let issued = issue_unscoped(&payload, &key);
    assert_eq!(issued.disclosures().len(), 1_000);
    let mut present = c.benchmark_group("sd_jwt_present_by_ratio");
    for (label, reveal_count) in [("10%", 100_usize), ("50%", 500), ("90%", 900)] {
        let digests: Vec<String> = issued
            .disclosures()
            .iter()
            .take(reveal_count)
            .map(Disclosure::digest)
            .collect();
        let reveal: Vec<&str> = digests.iter().map(String::as_str).collect();
        let presentation = issued
            .present(&reveal)
            .expect("selected disclosures present");
        assert_eq!(presentation.disclosures().len(), reveal_count);
        present.throughput(Throughput::Elements(reveal_count as u64));
        present.bench_function(label, |b| {
            b.iter(|| issued.present(&reveal).unwrap());
        });
    }
    present.finish();

    let mut disclosed = c.benchmark_group("sd_jwt_disclosed_payload_by_claims");
    for count in [20_usize, 200, 1_000] {
        let payload = Value::Object(flat_object(count));
        let token = issue_unscoped(&payload, &key);
        assert_eq!(token.disclosures().len(), count);
        assert_eq!(token.disclosed_payload().unwrap().len(), count);
        disclosed.throughput(Throughput::Elements(count as u64));
        disclosed.bench_with_input(BenchmarkId::from_parameter(count), &token, |b, token| {
            b.iter(|| token.disclosed_payload().unwrap());
        });
    }
    disclosed.finish();
}

/// Concealing the members of an object and the elements of an array.
fn concealment(c: &mut Criterion) {
    let mut objects = c.benchmark_group("sd_jwt_conceal_object");
    for members in [10_usize, 100] {
        let object = object_of(members);
        objects.bench_with_input(
            BenchmarkId::from_parameter(members),
            &object,
            |b, object| {
                b.iter(|| conceal(object, |_| true).unwrap());
            },
        );
    }
    objects.finish();

    let elements: Vec<Value> = (0..100).map(|i| json!({"part": i})).collect();
    c.bench_function("sd_jwt_conceal_elements_100", |b| {
        b.iter(|| conceal_elements(&elements, |_, _| true));
    });
}

/// Issuing and verifying a battery passport as an SD-JWT VC, and the wire format:
/// serialising, parsing, and disclosing all or half of the claims.
fn credential(c: &mut Criterion) {
    let (store, _dir) = keystore(KEY_ID);
    let passport: Passport = battery_passport();
    let payload = serde_json::to_value(&passport).unwrap();
    let policy = ProductGroupAccessPolicy::for_passport("battery", &passport.schema_version)
        .expect("the battery schema version is embedded");
    let vct = vct_for(ProductGroup::Battery, &passport.schema_version);
    let issuance = Issuance {
        issuer: ISSUER,
        vct: &vct,
        issued_at: ISSUED_AT,
        expires_at: Some(ISSUED_AT + 31_536_000),
        not_before: None,
        holder_key: None,
        status: None,
    };

    c.bench_function("sd_jwt_vc_issue_battery", |b| {
        b.iter(|| issue(&store, KEY_ID, &payload, &policy, &issuance).unwrap());
    });

    let issued = issue(&store, KEY_ID, &payload, &policy, &issuance).unwrap();
    assert!(
        issued.disclosures().len() > 1,
        "the fixture should conceal several claims, or present/disclose have nothing to do"
    );
    let serialised = issued.serialise();
    let now = Utc.timestamp_opt(ISSUED_AT + 60, 0).unwrap();
    let public_key = store.load_key(KEY_ID).unwrap().public_key();

    c.bench_function("sd_jwt_vc_verify_battery", |b| {
        b.iter(|| {
            verify(
                &serialised,
                &public_key,
                &vct,
                now,
                None,
                VerifyOptions::new(),
            )
            .unwrap()
        });
    });

    // The wire format on its own, without the signature check.
    c.bench_function("sd_jwt_serialise", |b| b.iter(|| issued.serialise()));
    c.bench_function("sd_jwt_parse", |b| {
        b.iter(|| SdJwt::parse(&serialised).unwrap());
    });
    c.bench_function("sd_jwt_disclosed_payload_all", |b| {
        b.iter(|| issued.disclosed_payload().unwrap());
    });

    // A holder revealing half of what was concealed.
    let digests: Vec<String> = issued
        .disclosures()
        .iter()
        .step_by(2)
        .map(|d| d.digest())
        .collect();
    let reveal: Vec<&str> = digests.iter().map(String::as_str).collect();
    c.bench_function("sd_jwt_present_half", |b| {
        b.iter(|| issued.present(&reveal).unwrap());
    });
}

criterion_group!(benches, concealment, credential, scaling);
criterion_main!(benches);
