#![no_main]
//! What the central registry answers. The fuzzer writes the words of a reply (known ones,
//! ones that nearly are, any others) and the target reads the reply, or it writes the whole
//! reply as JSON of its own.
//! Property: a registration is taken for successful only on a reply that says so and does not
//! also say otherwise, a word nobody taught this build is kept as it was sent, a result is
//! found under the identifier it was reported for and no other, and a reply that was read is
//! written back as the same reply.

use arbitrary::Arbitrary;
use dpp_registry::{
    AcceptedOperation, ItemOutcome, Page, RegistryTask, RegistryTaskItem, SubmissionOutcome,
    SubmissionReceipt, UniqueRegistrationIdentifier,
};
use libfuzzer_sys::fuzz_target;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const WORDS: &[&str] = &[
    "PENDING",
    "PROCESSING",
    "COMPLETED",
    "ERROR",
    "SUCCESS",
    "SUCCEEDED",
    "FAILURE",
    "FAILED",
    "ITEM_COMPLIANT",
    "ITEM_NON_COMPLIANT",
    "ITEM_VERSIONED",
    "NO_EFFECTIVE_CHANGE",
    "ACCEPTED",
    "REJECTED",
];

#[derive(Arbitrary, Debug)]
enum Word {
    Known(u8),
    LowerCase(u8),
    Padded(u8),
    Any(String),
}

impl Word {
    fn text(&self) -> String {
        let known = |n: &u8| WORDS[usize::from(*n) % WORDS.len()];
        match self {
            Self::Known(n) => known(n).to_owned(),
            Self::LowerCase(n) => known(n).to_lowercase(),
            Self::Padded(n) => format!("{} ", known(n)),
            Self::Any(text) => text.clone(),
        }
    }
}

#[derive(Arbitrary, Debug)]
enum Reply {
    Task {
        status: Word,
        result: Option<Word>,
    },
    Item {
        code: Option<Word>,
    },
    Receipt {
        outcome: Word,
        results: Vec<(u8, Word)>,
        asked: u8,
    },
    Json(String),
}

/// `value` read as a `T`, which has to be written back as something that reads the same.
fn read<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: Value) -> Option<T> {
    let read: T = serde_json::from_value(value).ok()?;
    let written = serde_json::to_value(&read).expect("a reply serialises");
    let again: T = serde_json::from_value(written).expect("a written reply reads back");
    assert_eq!(again, read);
    Some(read)
}

/// A known word is read as what it says, and any other is kept.
fn assert_kept(outcome: &SubmissionOutcome, sent: &str) {
    let says = match sent {
        "SUCCEEDED" => "SUCCESS",
        "FAILED" => "FAILURE",
        other => other,
    };
    assert_eq!(outcome.wire_str(), says, "{sent:?} was sent");
}

fn check_task(status: &str, result: Option<&str>) {
    let mut reply = json!({
        "taskId": "task-1",
        "taskType": "DPP_REGISTRATION",
        "status": status,
        "submittedAt": "2027-01-02T03:04:05Z",
    });
    if let Some(result) = result {
        reply["outcome"] = json!({ "outcomeResult": result });
    }
    let task: RegistryTask = read(reply).expect("a task whatever its words are");
    assert_kept(&task.status, status);

    let finished = matches!(status, "COMPLETED" | "SUCCESS" | "SUCCEEDED");
    let says_yes = matches!(result, Some("SUCCESS" | "SUCCEEDED"));
    match task.succeeded() {
        Some(true) => assert!(
            finished && says_yes,
            "status {status:?} with result {result:?} is taken for a registration"
        ),
        Some(false) => assert!(
            matches!(result, Some("FAILURE" | "FAILED"))
                && !matches!(status, "SUCCESS" | "SUCCEEDED")
        ),
        None => assert!(
            !(status == "COMPLETED" && says_yes),
            "a registration that was made is not known to be"
        ),
    }
}

fn check_item(code: Option<&str>) {
    let mut reply = json!({
        "taskId": "task-1",
        "taskItemIndex": 0,
        "taskType": "DPP_REGISTRATION",
        "outcomeMessage": {},
    });
    if let Some(code) = code {
        reply["outcomeMessage"]["code"] = json!(code);
    }
    let Some(item) = read::<RegistryTaskItem>(reply) else {
        return;
    };
    let outcome = item.item_outcome();
    assert_eq!(outcome.as_ref().map(ItemOutcome::wire_str), code);
    assert_eq!(
        outcome == Some(ItemOutcome::Compliant),
        code == Some("ITEM_COMPLIANT")
    );
}

fn check_receipt(outcome: &str, results: &[(u8, Word)], asked: u8) {
    let identifier = |n: u8| format!("https://id.example.com/01/09506000134352/21/{}", n % 16);
    let reply = json!({
        "correlationId": "corr-1",
        "outcome": outcome,
        "results": results
            .iter()
            .map(|(n, word)| json!({
                "uniqueProductIdentifier": identifier(*n),
                "outcome": word.text(),
            }))
            .collect::<Vec<_>>(),
    });
    let receipt: SubmissionReceipt = read(reply).expect("a receipt whatever its words are");
    assert_kept(&receipt.outcome, outcome);

    let asked = identifier(asked);
    let reported = results.iter().find(|(n, _)| identifier(*n) == asked);
    let found = receipt.result_for(&asked);
    assert_eq!(
        found.map(|result| &result.unique_product_identifier),
        reported.map(|_| &asked)
    );
    assert_eq!(
        found
            .and_then(|result| result.outcome.as_ref())
            .map(|outcome| outcome.wire_str().to_owned()),
        reported.map(|(_, word)| word.text())
    );
}

fuzz_target!(|reply: Reply| {
    match reply {
        Reply::Task { status, result } => {
            check_task(&status.text(), result.map(|word| word.text()).as_deref());
        }
        Reply::Item { code } => check_item(code.map(|word| word.text()).as_deref()),
        Reply::Receipt {
            outcome,
            results,
            asked,
        } => check_receipt(&outcome.text(), &results, asked),
        Reply::Json(text) => {
            let Ok(value) = serde_json::from_str::<Value>(&text) else {
                return;
            };
            read::<RegistryTask>(value.clone());
            read::<Page<RegistryTask>>(value.clone());
            read::<Page<RegistryTaskItem>>(value.clone());
            read::<SubmissionReceipt>(value.clone());
            read::<AcceptedOperation>(value.clone());
            read::<UniqueRegistrationIdentifier>(value);
        }
    }
});
