#![no_main]
//! A stored history of responsibility transfers, and what happens to it afterwards. The
//! fuzzer builds the records and then moves the chain on.
//! Property: a chain is read exactly when its history is one: each record is about this
//! passport and starts from the operator the completed ones before it left in charge, has at
//! most one outcome, is signed by both sides if completed, follows no open record, and has an
//! id no record before it has. The chain names the operator that history names, and whatever
//! is done to it, it can be stored and read again.

use arbitrary::Arbitrary;
use dpp_domain::transfer::TransferChain;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};

const THIS: &str = "0190a1b2-0000-7000-8000-000000000001";
const OTHER: &str = "0190a1b2-0000-7000-8000-000000000002";
const AT: &str = "2026-09-10T00:00:00Z";

#[derive(Arbitrary, Debug)]
struct Input {
    records: Vec<Record>,
    steps: Vec<Step>,
    /// Bytes to change in the stored text, which then need not be a chain at all.
    noise: Vec<(u16, u8)>,
}

#[derive(Arbitrary, Debug)]
struct Record {
    other_passport: bool,
    /// Whether it starts from the operator in charge, or from the one given.
    follows: bool,
    from: u8,
    to: u8,
    from_signed: bool,
    to_signed: bool,
    completed: bool,
    rejected: bool,
    cancelled: bool,
    /// Whether it takes the first record's id again.
    repeats: bool,
}

#[derive(Arbitrary, Debug)]
enum Step {
    Complete,
    Reject,
    Cancel,
    Start { to: u8, signed: bool, repeats: bool },
}

fn operator(n: u8) -> Value {
    json!({
        "did": format!("did:web:operator-{}.example", n % 4),
        "name": "Operator",
        "role": "manufacturer",
        "country": "DE",
    })
}

fn record(id: usize, from: u8, record: &Record) -> Value {
    let when = |set: bool| if set { json!(AT) } else { Value::Null };
    json!({
        "transferId": format!("0190a1b2-0000-7000-9000-{id:012x}"),
        "passportId": if record.other_passport { OTHER } else { THIS },
        "fromOperator": operator(from),
        "toOperator": operator(record.to),
        "reason": "sale",
        "fromSignature": record.from_signed.then_some("a.b.c"),
        "nodeAcceptanceAttestation": record.to_signed.then_some("d.e.f"),
        "initiatedAt": AT,
        "completedAt": when(record.completed),
        "rejectedAt": when(record.rejected),
        "cancelledAt": when(record.cancelled),
        "notes": null,
    })
}

/// Reads what the chain is stored as, and checks nothing about it changed.
fn assert_stored(chain: &TransferChain) {
    let stored = serde_json::to_value(chain).expect("a chain serialises");
    let read = TransferChain::from_value(&stored).expect("a chain the crate wrote is read back");
    assert_eq!(serde_json::to_value(&read).ok(), Some(stored));
}

fuzz_target!(|input: Input| {
    // The history as this target understands it, beside the records as stored.
    let mut in_charge = 0;
    let mut open = false;
    let mut sound = true;
    let mut completed = 0;
    let mut records = Vec::new();
    for entry in input.records.iter().take(8) {
        let from = if entry.follows { in_charge } else { entry.from };
        let repeated = entry.repeats && !records.is_empty();
        let id = if repeated { 0 } else { records.len() };
        records.push(record(id, from, entry));
        let outcomes = [entry.completed, entry.rejected, entry.cancelled];
        let outcomes = outcomes.into_iter().filter(|set| *set).count();
        sound &= !entry.other_passport
            && !repeated
            && from % 4 == in_charge % 4
            && outcomes <= 1
            && !open
            && (!entry.completed || (entry.from_signed && entry.to_signed));
        open = outcomes == 0;
        if entry.completed {
            in_charge = entry.to;
            completed += 1;
        }
    }
    let stored = json!({
        "passportId": THIS,
        "originalOperator": operator(0),
        "transfers": records,
    });

    if !input.noise.is_empty() {
        let mut text = stored.to_string().into_bytes();
        for (position, mask) in &input.noise {
            let position = usize::from(*position) % text.len();
            text[position] ^= mask;
        }
        if let Ok(value) = serde_json::from_slice::<Value>(&text)
            && let Ok(chain) = TransferChain::from_value(&value)
        {
            assert_stored(&chain);
        }
        return;
    }

    let read = TransferChain::from_value(&stored);
    assert_eq!(read.is_ok(), sound, "read {read:?} from {stored}");
    let Ok(mut chain) = read else {
        return;
    };
    assert_eq!(
        json!(chain.current_operator().did),
        operator(in_charge)["did"]
    );
    assert_eq!(chain.transfer_count(), completed);
    assert_eq!(chain.pending().is_some(), open);

    for step in input.steps.iter().take(8) {
        let before = (chain.current_operator().did.clone(), chain.transfer_count());
        let was_open = chain.pending().is_some();
        let done = match step {
            Step::Complete => chain.complete_pending("d.e.f".to_owned()).is_ok(),
            Step::Reject => chain.reject_pending().is_ok(),
            Step::Cancel => chain.cancel_pending().is_ok(),
            Step::Start {
                to,
                signed,
                repeats,
            } => {
                // The chain was read, so its ids are the ones below its length.
                let used = chain.records().len();
                let repeated = *repeats && used > 0;
                let mut next = record(
                    if repeated { 0 } else { used },
                    0,
                    &Record {
                        other_passport: false,
                        follows: true,
                        from: 0,
                        to: *to,
                        from_signed: *signed,
                        to_signed: false,
                        completed: false,
                        rejected: false,
                        cancelled: false,
                        repeats: repeated,
                    },
                );
                next["fromOperator"]["did"] = json!(chain.current_operator().did);
                let next = serde_json::from_value(next).expect("a record");
                let done = chain.initiate_transfer(next).is_ok();
                assert_eq!(
                    done,
                    !was_open && !repeated,
                    "a transfer starts only when none is open, under an id of its own"
                );
                done
            }
        };
        assert!(
            was_open || !done || matches!(step, Step::Start { .. }),
            "{step:?} was done to a chain with nothing open"
        );
        let after = (chain.current_operator().did.clone(), chain.transfer_count());
        if !(done && matches!(step, Step::Complete)) {
            assert_eq!(before, after, "{step:?} changed who is in charge");
        }
        assert_stored(&chain);
    }
});
