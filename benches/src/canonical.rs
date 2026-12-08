//! RFC 8785 canonicalisation — the byte form every signature is computed over
//! and every content-binding verifier recomputes. The `crypto` target times
//! signing as a whole; this isolates the part that grows with the document.

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use dpp_crypto::jws::canonical::canonicalize;
use serde_json::{Map, Value, json};

#[path = "fixtures.rs"]
mod fixtures;
use fixtures::battery_passport_with_materials;

/// RFC 8785 canonicalisation of a small payload and of whole passports.
fn canonical_benchmarks(c: &mut Criterion) {
    // The payload the `crypto` target signs, so the two reports can be read side
    // by side.
    let small = json!({"passport_id": "bench-001", "status": "draft"});
    c.bench_function("jcs_small_payload", |b| {
        b.iter(|| canonicalize(&small).unwrap());
    });

    // A whole passport, as it is signed. Throughput is the canonical size.
    let mut group = c.benchmark_group("jcs_passport");
    for materials in [1_usize, 500] {
        let value = serde_json::to_value(battery_passport_with_materials(materials)).unwrap();
        let size = canonicalize(&value).unwrap().len();
        group.throughput(Throughput::Bytes(size as u64));
        group.bench_with_input(
            BenchmarkId::from_parameter(materials),
            &value,
            |b, value| {
                b.iter(|| canonicalize(value).unwrap());
            },
        );
    }
    group.finish();

    let mut hash_group = c.benchmark_group("content_hash_passport");
    for materials in [1_usize, 500] {
        let value = serde_json::to_value(battery_passport_with_materials(materials)).unwrap();
        let size = canonicalize(&value).unwrap().len();
        assert!(dpp_rules::canonical::content_hash(&value).is_ok());
        hash_group.throughput(Throughput::Bytes(size as u64));
        hash_group.bench_with_input(
            BenchmarkId::from_parameter(materials),
            &value,
            |b, value| b.iter(|| dpp_rules::canonical::content_hash(value).unwrap()),
        );
    }
    hash_group.finish();

    let ascii = keyed_document("ascii-key", "padding-padding-padding");
    let unicode = keyed_document("unicode-𝄞-key", "padding-padding");
    let floats = json!({"values": vec![1234.56789_f64; 10_000]});
    let mut shapes = c.benchmark_group("jcs_shapes");
    for (name, value) in [
        ("ascii_keys", ascii),
        ("non_bmp_keys", unicode),
        ("float_heavy", floats),
    ] {
        let size = serde_json::to_vec(&value).unwrap().len();
        assert!(
            (90 * 1024..=120 * 1024).contains(&size),
            "{name} fixture is {size} bytes"
        );
        let canonical = canonicalize(&value).expect("shape canonicalizes");
        assert!(!canonical.is_empty());
        shapes.throughput(Throughput::Bytes(size as u64));
        shapes.bench_function(name, |b| b.iter(|| canonicalize(&value).unwrap()));
    }
    shapes.finish();
}

fn keyed_document(prefix: &str, suffix: &str) -> Value {
    let members: Map<String, Value> = (0..1_500)
        .map(|index| {
            (
                format!("{prefix}-{index:04}-{suffix}"),
                Value::String("x".repeat(32)),
            )
        })
        .collect();
    Value::Object(members)
}

criterion_group!(benches, canonical_benchmarks);
criterion_main!(benches);
