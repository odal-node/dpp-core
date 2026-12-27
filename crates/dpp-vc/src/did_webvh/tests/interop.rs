//! Histories that other programs made.

use super::super::{DidWebvhError, DidWebvhHistory, LogEntryError};
use super::common::now;

/// The DID of the last entry of `log`, by its text.
fn did_of(log: &str) -> String {
    let last = log.lines().last().expect("an entry");
    let entry: serde_json::Value = serde_json::from_str(last).expect("JSON");
    entry["state"]["id"].as_str().expect("an id").to_owned()
}

macro_rules! suite {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!("fixtures/didwebvh-test-suite/", $name, ".jsonl")),
        )
    };
}

/// The logs of the method's own test suite, with the `versionId` its expected result has.
/// Two more use witnesses, see below.
#[test]
fn the_official_vectors_read_as_their_suite_says() {
    for ((name, log), version_id) in [
        (
            suite!("basic-create"),
            "1-QmPFhMuZH9gjY2JZgyyrgRuFTywQ4mDhoKGVoGE8uy7hFD",
        ),
        (
            suite!("basic-update"),
            "2-QmXbbxspnFjjt5FX9QEdn8C6D8FZJsFceQdoHFTx89fyT4",
        ),
        (
            suite!("deactivate"),
            "2-QmP1fRb7yZUHMw7ieQnuN76Du1K3YyyBzt3frnVBj8jHLS",
        ),
        (
            suite!("key-rotation"),
            "2-QmUEMpQDb8qd1FUDDzDZnX2M5TrEGnGdGEn3bVS9bxTXC3",
        ),
        (
            suite!("multi-update"),
            "3-QmcBmgKUvnyuNyVVUkZYzt3yor9QfAFm2hwGwToaLLH6HK",
        ),
        (
            suite!("multiple-update-keys"),
            "2-QmNe8DPtCc9DGFQioytZie2kLzoGZk9KhrEHEqudCyjxTd",
        ),
        (
            suite!("portable"),
            "1-QmeJyXiNaZoBBBnZtsZyWrhsAbEfgLToLuxxsdggj74iZc",
        ),
        (
            suite!("portable-move"),
            "2-QmPXJqzR5jpkYqmpHAxERWR6XsTdssVLFtgbXbjsmAuA2t",
        ),
        (
            suite!("pre-rotation"),
            "1-QmXr1NpRE3dPZjrc47fLGbMyB5rpDpNG2gPYfab7Ejof6n",
        ),
        (
            suite!("pre-rotation-consume"),
            "2-Qmd4qbQxRcWFyA5SfMQRmKSefKLWHojfcULbbo8PqtPT6S",
        ),
        (
            suite!("services"),
            "2-QmT8NgQGNe7Y6SjWyETpouAwe1cRUEnmyXRpgRPSAb8PCg",
        ),
    ] {
        let history = DidWebvhHistory::read(&did_of(log), log, now())
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        let last = history.versions().last().expect("a version");
        assert_eq!(last.version_id, version_id, "{name}");
        assert_eq!(history.is_deactivated(), name == "deactivate", "{name}");
        assert_eq!(history.current().is_none(), name == "deactivate", "{name}");
    }
}

#[test]
fn a_log_with_witnesses_is_refused_and_not_read_without_them() {
    for (name, log) in [suite!("witness-threshold"), suite!("witness-update")] {
        let refusal = DidWebvhHistory::read(&did_of(log), log, now());
        let expected = DidWebvhError::Entry {
            number: 1,
            reason: LogEntryError::Witnesses,
        };
        assert_eq!(refusal, Err(expected), "{name}");
    }
}

/// The two with witnesses, each with the file of their proofs. In the second, an entry asks
/// for one witness where there were two, and it is the two who approve that entry.
#[test]
fn the_official_vectors_with_witnesses_read_with_their_proofs() {
    for ((name, log), file, version_id) in [
        (
            suite!("witness-threshold"),
            include_str!("fixtures/didwebvh-test-suite/witness-threshold.witness.json"),
            "1-QmW1kazgpSeCNX4kZghibxLU2ye8nr6dqADhQiTz3qPD1C",
        ),
        (
            suite!("witness-update"),
            include_str!("fixtures/didwebvh-test-suite/witness-update.witness.json"),
            "2-QmT9zq4vRpeRfFxB5T3E93rCa4K3hGxvXGsQPFNx8Dzmka",
        ),
    ] {
        let read = |file| DidWebvhHistory::read_witnessed(&did_of(log), log, file, now());
        let history = read(file).unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        let last = history.versions().last().expect("a version");
        assert_eq!(last.version_id, version_id, "{name}");
        let refusal = DidWebvhError::Entry {
            number: 1,
            reason: LogEntryError::Unwitnessed,
        };
        assert_eq!(read("[]"), Err(refusal), "{name}: without a proof");
    }
}

/// A start, a new key and a move, each time with the next key announced.
#[test]
fn histories_of_two_other_programs_read_under_both_addresses() {
    for (name, log) in [
        ("didwebvh-rs", include_str!("fixtures/didwebvh-rs.jsonl")),
        ("didwebvh-ts", include_str!("fixtures/didwebvh-ts.jsonl")),
    ] {
        let new = did_of(log);
        assert!(new.ends_with(":volta.example"), "{name}");
        let old = new.replace("volta", "acme");
        for did in [&new, &old] {
            let history = DidWebvhHistory::read(did, log, now())
                .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
            assert_eq!(history.versions().len(), 3, "{name}");
            assert_eq!(history.current().expect("a version").did(), new, "{name}");
        }
        let elsewhere = new.replace("volta", "elsewhere");
        let refusal = DidWebvhHistory::read(&elsewhere, log, now());
        assert_eq!(refusal, Err(DidWebvhError::OtherDid), "{name}");
    }
}
