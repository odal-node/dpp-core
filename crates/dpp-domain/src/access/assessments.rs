//! What a passport's own assessments may say about its product data.
//!
//! `complianceResult` and `lintResult` are computed over the whole of `productGroupData`, the
//! fields a reader may not see included, and each has one class for all of it. Two things in
//! them reach past the class of a single field:
//!
//! - **A hash over data the reader does not see in full.** Whoever holds the rest can hash
//!   every value a hidden field might have, and compare. `complianceResult.inputHash` covers
//!   all of `productGroupData`, so no view carries it. The hash in a calculation's `receipt` is
//!   there for whoever audits the calculation, and goes only to the audience of conformity
//!   evidence.
//! - **A note about one field.** It says what the field holds, so it goes where its field goes.

use serde_json::Value;

use crate::disclosure::{Audience, Disclosure};
use crate::passport::PASSPORT_PROOF_FIELDS;

use super::passport_view::may_see_payload_field;
use super::policy::{DocumentScope, ProductGroupAccessPolicy, keys_match_normalized};

const COMPLIANCE_RESULT: &str = "complianceResult";

/// The lists of notes in a passport: the member that holds each, and its name there.
const NOTES: &[(&str, &str)] = &[
    (COMPLIANCE_RESULT, "violations"),
    (COMPLIANCE_RESULT, "warnings"),
    ("lintResult", "findings"),
];

/// Take out the hashes over data that `audience` does not see in full.
pub(super) fn drop_input_hashes(document: &mut Value, audience: Audience) {
    let Some(result) = document
        .get_mut(COMPLIANCE_RESULT)
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    result.remove("inputHash");
    if !audience.may_see(Disclosure::Conformity)
        && let Some(receipt) = result.get_mut("receipt").and_then(Value::as_object_mut)
    {
        receipt.remove("inputHash");
    }
}

/// Keep the notes that `keep` allows.
///
/// It is given the member that holds the note, and the dotted path below `productGroupData` of
/// the field the note is about. The path is empty for a note about no single field. A list that
/// ends up empty goes too, because a passport never writes an empty one: left behind, it would
/// say that a note was taken out.
pub(super) fn retain_notes(document: &mut Value, keep: impl Fn(&str, &str) -> bool) {
    for &(holder, list) in NOTES {
        let Some(holder_value) = document.get_mut(holder).and_then(Value::as_object_mut) else {
            continue;
        };
        let Some(notes) = holder_value.get_mut(list).and_then(Value::as_array_mut) else {
            continue;
        };
        let before = notes.len();
        notes.retain(|note| keep(holder, &field_of(note)));
        if notes.is_empty() && before > 0 {
            holder_value.remove(list);
        }
    }
}

/// The field a note names, as a dotted path below `productGroupData`.
///
/// A note names it as a JSON pointer or as a bare name, from the root of the product data or of
/// the passport. A step into a list is left out, since a class belongs to a field and not to
/// one element.
fn field_of(note: &Value) -> String {
    let field = note.get("field").and_then(Value::as_str).unwrap_or("");
    let mut steps: Vec<String> = field
        .split('/')
        .filter(|step| !step.is_empty() && step.parse::<usize>().is_err())
        .map(|step| step.replace("~1", "/").replace("~0", "~"))
        .collect();
    if steps.first().is_some_and(|step| step == "productGroupData") {
        steps.remove(0);
    }
    steps.join(".")
}

/// Whether `payload` states the field at `path`, in any element where a list is on the way.
/// Names are compared as the policy compares them.
pub(super) fn states(payload: &Value, path: &str) -> bool {
    let (step, rest) = match path.split_once('.') {
        Some((step, rest)) => (step, Some(rest)),
        None => (path, None),
    };
    match payload {
        Value::Array(items) => items.iter().any(|item| states(item, path)),
        Value::Object(members) => members.iter().any(|(name, value)| {
            keys_match_normalized(name, step) && rest.is_none_or(|rest| states(value, rest))
        }),
        _ => false,
    }
}

/// `document`, a whole passport, for one text that readers of every audience will hold.
///
/// Such a text, a credential for example, is made once and shown to readers who are not known
/// yet. It keeps none of the passport's signatures ([`PASSPORT_PROOF_FIELDS`]), because each
/// one contains the whole text it signs, hidden fields included. It keeps no hash over the
/// product data, and a note only where everybody who sees the note may see its field.
/// [`redact_passport`](super::redact_passport) does the same for one audience.
#[must_use]
pub fn without_revealing_details(document: &Value, policy: &ProductGroupAccessPolicy) -> Value {
    let mut document = document.clone();
    if let Some(members) = document.as_object_mut() {
        for proof in PASSPORT_PROOF_FIELDS {
            members.remove(*proof);
        }
    }
    drop_input_hashes(&mut document, Audience::Public);
    retain_notes(&mut document, |holder, field| {
        let class = policy.disclosure_for_path(&[holder], DocumentScope::Envelope);
        [
            Audience::Public,
            Audience::LegitimateInterest,
            Audience::Authority,
        ]
        .into_iter()
        .filter(|audience| audience.may_see(class))
        .all(|audience| field.is_empty() || may_see_payload_field(policy, audience, field))
    });
    document
}
