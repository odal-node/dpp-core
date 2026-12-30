use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use dpp_crypto::{
    jws::canonicalize, jws::signer, jws::verifier as jws_verifier, keystore::KeyStore,
};
use serde_json::json;

#[path = "fixtures.rs"]
mod fixtures;
use fixtures::{battery_passport_with_materials, keystore};
use tempfile::TempDir;

/// A key store with one key, and what the sign and verify benches share: the
/// payload, its signature, and the key's public half. The `TempDir` holds the
/// store's file and must outlive the store.
fn setup() -> (
    KeyStore,
    TempDir,
    String,
    serde_json::Value,
    String,
    dpp_crypto::jws::PublicKey,
) {
    let (store, dir) = keystore("bench");

    let payload = json!({"passport_id": "bench-001", "status": "draft"});
    let jws = signer::sign(&store, "bench", &payload, "bench-kid").expect("sign");

    let public_key = store.load_key("bench").expect("load key").public_key();

    (store, dir, "bench".to_owned(), payload, jws, public_key)
}

/// Signing and verifying a small payload, then whole passports of 1, 50 and 500
/// materials.
fn crypto_benchmarks(c: &mut Criterion) {
    let (store, _dir, key_id, payload, jws, public_key) = setup();

    c.bench_function("jws_sign", |b| {
        b.iter(|| signer::sign(&store, &key_id, &payload, "bench-kid").unwrap());
    });

    c.bench_function("jws_verify_via_store", |b| {
        b.iter(|| signer::verify(&store, &key_id, &jws).unwrap());
    });

    c.bench_function("jws_verify_standalone", |b| {
        b.iter(|| jws_verifier::verify_jws(&jws, &public_key).unwrap());
    });

    // The payload above is two keys; a published passport is the whole record.
    // Signing canonicalises the payload and then signs it, so the cost grows with
    // the document, and Ed25519 itself is the constant part. Throughput is the
    // canonical size of what is signed.
    let signed: Vec<_> = [1_usize, 50, 500]
        .into_iter()
        .map(|materials| {
            let payload = serde_json::to_value(battery_passport_with_materials(materials)).unwrap();
            let bytes = canonicalize(&payload).unwrap().len() as u64;
            let jws = signer::sign(&store, &key_id, &payload, "bench-kid").unwrap();
            (materials, payload, jws, bytes)
        })
        .collect();

    let mut sign = c.benchmark_group("jws_sign_passport");
    for (materials, payload, _, bytes) in &signed {
        sign.throughput(Throughput::Bytes(*bytes));
        sign.bench_with_input(
            BenchmarkId::from_parameter(materials),
            payload,
            |b, payload| b.iter(|| signer::sign(&store, &key_id, payload, "bench-kid").unwrap()),
        );
    }
    sign.finish();

    let mut verify = c.benchmark_group("jws_verify_passport");
    for (materials, _, jws, bytes) in &signed {
        verify.throughput(Throughput::Bytes(*bytes));
        verify.bench_with_input(BenchmarkId::from_parameter(materials), jws, |b, jws| {
            b.iter(|| jws_verifier::verify_jws(jws, &public_key).unwrap())
        });
    }
    verify.finish();
}

/// Opening a store derives its keys with Argon2id, which is slow on purpose: the
/// cost is the work factor an attacker with a copy of the file also pays per
/// guess. It is paid once per process start, not per request. A faster figure
/// here is a weaker store, not an optimisation, so this is here to make a change
/// to the parameters visible, not to be driven down.
fn keystore_benchmarks(c: &mut Criterion) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = dir.path().join("keystore.json");
    let passphrase = uuid::Uuid::now_v7().to_string();
    KeyStore::create(&path, &passphrase)
        .expect("create store")
        .generate_key("bench")
        .expect("generate key");

    let mut group = c.benchmark_group("keystore");
    group.sample_size(10);
    group.bench_function("open_existing", |b| {
        // Dropped inside the routine. A store holds its file's lock until it is
        // dropped, and `iter` keeps what the routine returns alive until the batch
        // ends, so returning it would make the second open of the batch refuse.
        b.iter(|| drop(KeyStore::open(&path, &passphrase).unwrap()));
    });
    group.finish();
}

criterion_group!(benches, crypto_benchmarks, keystore_benchmarks);
criterion_main!(benches);
