# Benchmark study results

This page records what the Criterion scaling sweeps measured and what each result does and
does not show. It gives relative growth within each sweep, not absolute timings: the figures
describe one revision on one workstation, and they are library microbenchmarks, not service
latency. The fuzz targets and property tests are recorded separately in
[FUZZ-STUDIES.md](FUZZ-STUDIES.md).

## Revision and measurement conditions

- Revision: `5e8248e0f5d3b52ad93c5b4dd20e09451c8c3634`.
- Toolchain: `rustc 1.100.0 (0ef1bc386 2026-11-09)`.
- Machine: Intel Core i5-8500 at 3.00 GHz, 6 cores, 15 GiB RAM, Linux kernel
  `6.12.116+deb13-amd64`.
- One run of `cargo bench -p dpp-benches`, with nothing else running and no CPU-throttling
  wrapper. Ratios below use Criterion's central estimate for each case.
- CI also ran the same benches on a shared runner
  ([workflow run](https://github.com/odal-node/dpp-core/actions/runs/48036471194)). Its
  `criterion-reports` artifact is kept for 30 days, and its figures come from a different
  machine, so they are not comparable with the run described here.

## Scaling verdicts

| Sweep | What it measured | Verdict |
|---|---|---|
| Status List by size | Decoding sparse lists of 131,072, 1,048,576, 16,777,216 and 134,217,728 bits (the decoder's 16 MiB cap) | Not one linear slope. The cost per decoded byte roughly halved from 131,072 to 16,777,216 bits, then about tripled at the cap. |
| Status List by density | Decoding 1,048,576-bit lists with 0.1%, 1%, 10% and 50% of bits set at random | Not monotonic in density: the 10% list was the slowest, about 6× the 50% list and 15× the 0.1% list. Cost follows how much of the compressed stream must be decoded symbol by symbol, not how many bits are set. Equivalent random lists gzip to about 2%, 13%, 56% and 100% of their decoded size: the 50% list does not compress, so gzip stores it and decoding it is mostly a copy. |
| SD-JWT concealment by claim count | Concealing 20, 200 and 1,000 flat claims | About linear above 200 claims (5× the claims, 4.8× the time). Below that a fixed cost per call is still visible: 10× the claims from 20 to 200 cost 6.7× the time. |
| SD-JWT concealment by depth | Concealing a chain nested 1, 4 and 8 levels deep, 20 claims per level | Grows with the total number of claims (20, 80, 160). Nesting adds little beyond the claims it adds: 160 nested claims cost about what a flat object of that size does. |
| SD-JWT presentation by reveal ratio | Presenting 10%, 50% and 90% of 1,000 disclosures | Time grew 2.6× from 10% to 90%. `present` hashes every disclosure and compares each digest against every requested one, so part of its work grows with disclosures × reveals. With the disclosure count fixed, this sweep cannot separate that part from hashing and payload reconstruction; a sweep that varies the disclosure count at a fixed ratio is needed. |
| SD-JWT disclosed payload | Rebuilding the disclosed payload with 20, 200 and 1,000 disclosures | About linear (5× the disclosures, 5.5× the time). |
| Schema first use | Compiling each current product-group schema on a fresh registry and validating one document | Varies by product group: battery was the slowest, about 3.9× the fastest (aluminium). |
| Typed lints | Battery and textile lints on minimal valid payloads | Single-shape checks, not a sweep. They show the lints' fixed cost on payloads with few optional fields filled, not their cost on full payloads. |
| Passport validation by materials | `validate_passport` on battery passports with 1, 50 and 500 material entries | Flat: the three cases are within 1.5% of each other. `validate_passport` checks the passport's invariants, its product-group data and its personal-data rules, and does not iterate `Passport.materials`, so this measures the current gate's scope, not bill-of-materials scaling. |
| Shared content hash | `content_hash` on passports with 1 and 500 materials, beside RFC 8785 canonicalisation alone | Grows with passport size (26× from 1 to 500 materials). It cost about twice canonicalisation alone at both sizes; the difference holds both the SHA-256 pass and a second serialisation of the input, which this sweep does not separate. |
| RFC 8785 document shapes | Canonicalising roughly 100 KiB documents with ASCII keys, keys outside the Basic Multilingual Plane, and float-heavy values | Keys outside the BMP cost the same as ASCII keys, although their UTF-16 sort order differs from UTF-8's. The float-heavy document cost about half as much. |

The benchmark run exited successfully. Gnuplot reported `Bad format character` for the two
groups whose case names contain `%` (presentation by reveal ratio and Status List by
density), so their plots may be incomplete; Criterion's estimates and raw data for them are
complete.

## Out of scope

These sweeps time library calls. A served process's p99 latency and request rate,
WebAssembly fuel budgets, and one-time loading of a ruleset bundle are not measured here.
Allocation counts are not measured either.

## Reproducing the measurements

```bash
cargo bench -p dpp-benches                                # the full suite
cargo bench -p dpp-benches --bench status_list            # one bench file
cargo bench -p dpp-benches --bench sd_jwt -- --test       # check the fixtures, no timing
```

Run on an otherwise idle machine without a CPU-throttling wrapper, and record the revision,
CPU, memory, operating system and Rust toolchain beside any figure you quote. Criterion
writes its estimates and reports under `target/criterion/`.
