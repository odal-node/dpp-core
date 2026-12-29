//! Logs whose changes witnesses have to approve.

use serde_json::{Value, json};

use super::super::proof::ENTRIES_HASHED;
use super::super::{
    DidWebvhError, DidWebvhHistory, DidWebvhLog, DidWebvhWriteError, LogEntryError,
};
use super::common::{Log, key, multikey, now, proof};

/// The `witness` parameter: so many of the witnesses called `names`.
fn witness(threshold: usize, names: &[&str]) -> Value {
    let witnesses = names
        .iter()
        .map(|name| json!({"id": format!("did:key:{}", multikey(name))}));
    json!({"threshold": threshold, "witnesses": witnesses.collect::<Vec<_>>()})
}

/// A log of `entries` entries that needs the approval of `threshold` of `names` from the start.
fn log(threshold: usize, names: &[&str], entries: usize) -> Log {
    let list = witness(threshold, names);
    let start = Log::start_with(|draft| draft.parameters["witness"] = list);
    (1..entries).fold(start, |log, _| log.then(|_| {}))
}

fn version_id(log: &Log, number: usize) -> Value {
    log.entries[number - 1]["versionId"].clone()
}

/// A witness file: each pair is a witness and the number of the entry it approves.
fn file(log: &Log, approvals: &[(&str, usize)]) -> Value {
    let items = approvals.iter().map(|(name, number)| {
        let id = version_id(log, *number);
        let proof = proof(&json!({"versionId": id}), name, "eddsa-jcs-2022");
        json!({"versionId": id, "proof": [proof]})
    });
    items.collect()
}

fn read(log: &Log, file: &Value) -> Result<DidWebvhHistory, DidWebvhError> {
    DidWebvhHistory::read_witnessed(&log.did, &log.text(), &file.to_string(), now())
}

fn unwitnessed(number: usize) -> Option<DidWebvhError> {
    let reason = LogEntryError::Unwitnessed;
    Some(DidWebvhError::Entry { number, reason })
}

#[test]
fn a_log_with_enough_approvals_is_read_and_one_without_is_not() {
    let log = log(2, &["w1", "w2", "w3"], 3);
    let all = file(&log, &[("w1", 3), ("w3", 3)]);
    let history = read(&log, &all).expect("two of three approved it");
    assert_eq!(history.versions().len(), 3);
    assert_eq!(read(&log, &json!([])).err(), unwitnessed(1), "nobody");

    // An approval stands for the entries before it, and never for those after it.
    for (approvals, first_without) in [
        (vec![("w1", 3)], 1),
        (vec![("w1", 3), ("w2", 1)], 2),
        (vec![("w1", 2), ("w2", 2), ("w3", 2)], 3),
        (vec![("w1", 1), ("w1", 2), ("w1", 3)], 1),
        (vec![("w1", 3), ("w1", 3)], 1),
        (vec![("w1", 3), ("stranger", 3)], 1),
    ] {
        let refusal = read(&log, &file(&log, &approvals)).err();
        assert_eq!(refusal, unwitnessed(first_without), "{approvals:?}");
    }
    let spread = file(
        &log,
        &[("w1", 1), ("w2", 3), ("w3", 2), ("w1", 3), ("w1", 2)],
    );
    assert!(read(&log, &spread).is_ok(), "the latest of each counts");
}

/// The file may hold any number of proofs for one version, the same one again and again
/// included.
#[test]
fn a_version_is_hashed_once_for_all_the_proofs_of_its_witnesses() {
    let log = log(1, &["w1"], 2);
    let mut file = file(&log, &[("w1", 2)]);
    let proof = file[0]["proof"][0].clone();
    file[0]["proof"] = Value::Array(vec![proof; 50]);
    let before = ENTRIES_HASHED.get();
    read(&log, &file).expect("a history");
    let hashed = ENTRIES_HASHED.get() - before;
    assert_eq!(
        hashed, 3,
        "one hash for each entry, and one for the version"
    );
}

/// The first list counts at once. One that replaces it counts from the entry after, so
/// nobody can appoint the witnesses who approve their own appointment.
#[test]
fn a_new_list_counts_from_the_entry_after_the_one_that_brings_it() {
    let set = |value: Value| {
        move |draft: &mut super::common::Draft| {
            draft.parameters = json!({"witness": value});
        }
    };
    let replaced = log(1, &["old"], 1)
        .then(set(witness(1, &["new"])))
        .then(|_| {});
    for (approvals, refusal) in [
        (vec![("old", 2), ("new", 3)], None),
        (vec![("old", 1), ("new", 3)], unwitnessed(2)),
        (vec![("new", 3)], unwitnessed(1)),
        (vec![("old", 3)], unwitnessed(3)),
    ] {
        let answer = read(&replaced, &file(&replaced, &approvals));
        assert_eq!(answer.err(), refusal, "{approvals:?}");
    }

    let ended = log(1, &["old"], 1).then(set(json!({}))).then(|_| {});
    assert!(read(&ended, &file(&ended, &[("old", 2)])).is_ok());
    let refusal = read(&ended, &file(&ended, &[("old", 1)])).err();
    assert_eq!(refusal, unwitnessed(2), "the entry that ends it");

    let begun_later = Log::start().then(set(witness(1, &["new"]))).then(|_| {});
    assert!(read(&begun_later, &file(&begun_later, &[("new", 3)])).is_ok());
    let refusal = read(&begun_later, &file(&begun_later, &[])).err();
    assert_eq!(refusal, unwitnessed(2), "the entry that begins it");
}

#[test]
fn a_proof_that_does_not_count_is_passed_over() {
    let log = log(1, &["w1"], 2);
    let id = version_id(&log, 2);
    let approval = json!({"versionId": id});
    let good = proof(&approval, "w1", "eddsa-jcs-2022");
    let edited = |name: &str, value: Value| {
        let mut proof = good.clone();
        proof[name] = value;
        json!([{"versionId": id, "proof": [proof]}])
    };
    let another = super::common::Log::start_with(|draft| {
        draft.parameters["witness"] = witness(1, &["w1"]);
        draft.time = "2024-03-02T12:00:00Z".to_owned();
    });
    let (w1, w2) = (multikey("w1"), multikey("w2"));
    for (why, file) in [
        ("another cryptosuite", {
            let proof = proof(&approval, "w1", "ecdsa-jcs-2019");
            json!([{"versionId": id, "proof": [proof]}])
        }),
        (
            "another purpose",
            edited("proofPurpose", json!("authentication")),
        ),
        (
            "a key and a fragment that differ",
            edited("verificationMethod", json!(format!("did:key:{w1}#{w2}"))),
        ),
        ("a signature over the whole entry", {
            let mut entry = log.entries[1].clone();
            entry.as_object_mut().expect("an entry").remove("proof");
            let proof = proof(&entry, "w1", "eddsa-jcs-2022");
            json!([{"versionId": id, "proof": [proof]}])
        }),
        (
            "a signature for the entry before",
            json!([{"versionId": id, "proof": [
                proof(&json!({"versionId": version_id(&log, 1)}), "w1", "eddsa-jcs-2022"),
            ]}]),
        ),
        ("an approval of another DID", file(&another, &[("w1", 1)])),
        ("an approval of an entry that is not published", {
            let id = "3-QmQuf4Ficd9An6KLaZeddjRARvUe7p3iXaYwrxUiy5xqCg";
            let proof = proof(&json!({"versionId": id}), "w1", "eddsa-jcs-2022");
            json!([{"versionId": id, "proof": [proof]}])
        }),
        (
            "items of another form",
            json!([1, {}, {"versionId": id}, {"versionId": id, "proof": good}, {"proof": [good]}]),
        ),
    ] {
        assert_eq!(read(&log, &file).err(), unwitnessed(1), "{why}");
        // Beside a proof that counts, it does no harm.
        let mut items = file.as_array().expect("a list").clone();
        items.push(json!({"versionId": id, "proof": [good]}));
        assert!(read(&log, &json!(items)).is_ok(), "{why}, and a good one");
    }
}

#[test]
fn a_list_of_witnesses_with_a_mistake_is_not_read_as_no_list() {
    let sound = witness(1, &["w1", "w2"]);
    let with = |name: &str, value: Value| {
        let mut list = sound.clone();
        list[name] = value;
        list
    };
    let id = |id: String| json!([{"id": id}]);
    let p256 = "did:key:zDnaerDaTF5BXEavCrfRZEk316dpbLsfPDZ3WJ5hRTPFU2169";
    for list in [
        json!([]),
        json!("w1"),
        json!(true),
        json!({"threshold": 1}),
        json!({"witnesses": sound["witnesses"]}),
        with("threshold", json!(0)),
        with("threshold", json!(-1)),
        with("threshold", json!(1.5)),
        with("threshold", json!("1")),
        with("threshold", Value::Null),
        with("threshold", json!(3)),
        with("witnesses", json!([])),
        with("witnesses", json!({})),
        with("witnesses", json!([{}])),
        with("witnesses", json!(["w1"])),
        with("witnesses", id(multikey("w1"))),
        with("witnesses", id("did:web:example.com".to_owned())),
        with("witnesses", id(p256.to_owned())),
        with("witnesses", id(format!("did:key:{0}#{0}", multikey("w1")))),
        witness(1, &["w1", "w1"]),
        witness(2, &["w1", "w1"]),
    ] {
        let log = Log::start_with(|draft| draft.parameters["witness"] = list.clone());
        let approved = file(&log, &[("w1", 1), ("w2", 1)]);
        let reason = LogEntryError::Parameter("witness".to_owned());
        let refusal = Some(DidWebvhError::Entry { number: 1, reason });
        assert_eq!(read(&log, &approved).err(), refusal, "{list}");
        assert_eq!(log.read().err(), refusal, "{list}, without the file");
    }
    let log = Log::start_with(|draft| draft.parameters["witness"] = sound.clone());
    assert!(read(&log, &file(&log, &[("w2", 1)])).is_ok());
}

/// Whoever reads that the file is missing knows that it is the only thing missing.
#[test]
fn the_file_is_asked_for_only_when_the_log_is_sound() {
    let missing = |number| {
        let reason = LogEntryError::Witnesses;
        Some(DidWebvhError::Entry { number, reason })
    };
    assert_eq!(log(1, &["w1"], 2).read().err(), missing(1));
    let later = Log::start().then(|draft| {
        draft.parameters = json!({"witness": witness(1, &["w1"])});
    });
    assert_eq!(later.read().err(), missing(2));

    let forged = log(1, &["w1"], 1).then(|draft| draft.signer = "thief");
    let approved = file(&forged, &[("w1", 2)]);
    let reason = LogEntryError::UnauthorizedKey;
    let refusal = Some(DidWebvhError::Entry { number: 2, reason });
    assert_eq!(forged.read().err(), refusal);
    assert_eq!(
        read(&forged, &approved).err(),
        refusal,
        "witnesses do not stand in for the maker's key"
    );
}

#[test]
fn a_file_that_is_no_list_is_refused_and_one_nobody_needs_is_not_read() {
    let needs = log(1, &["w1"], 1);
    let needs_none = Log::start();
    for file in ["", "{}", "null", "[", "[]x"] {
        let read = |log: &Log| DidWebvhHistory::read_witnessed(&log.did, &log.text(), file, now());
        assert_eq!(
            read(&needs).err(),
            Some(DidWebvhError::WitnessFile),
            "{file:?}"
        );
        assert_eq!(read(&needs_none), needs_none.read(), "{file:?}");
    }
}

/// A log with witnesses can be read here, and only its own program changes it.
#[test]
fn a_log_with_witnesses_is_not_taken_up_for_writing() {
    let log = log(1, &["w1"], 1);
    let reason = LogEntryError::Witnesses;
    let refusal = DidWebvhError::Entry { number: 1, reason };
    let opened = DidWebvhLog::open(&log.did, &log.text(), now());
    assert_eq!(opened, Err(DidWebvhWriteError::Refused(refusal)));
    assert_eq!(key("w1").public_key().multikey(), multikey("w1"));
}
