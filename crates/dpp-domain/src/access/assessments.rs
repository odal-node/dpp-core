//! What a passport's own assessments may say about its product data.
//!
//! `complianceResult` and `lintResult` are computed over the whole of `productGroupData`, the
//! fields a reader may not see included, and each has one class for all of it. Two things in
//! them reach past the class of a single field:
//!
//! - **A hash over data the reader does not see in full.** Whoever holds the rest can hash
//!   every value a hidden field might have, and compare. `complianceResult.inputHash` covers
//!   all of `productGroupData`, so no view carries it. The hash in a calculation's `receipt` is
//!   there for whoever audits the calculation, and goes only where conformity evidence goes.
//! - **A note about one field.** It says what the field holds, so it goes where its field goes.

use serde_json::Value;

use crate::disclosure::{Audience, Disclosure, DisclosureSet};
use crate::passport::PASSPORT_PROOF_FIELDS;

use super::filter::PERSONAL_DATA;
use super::passport_view::ProductData;
use super::policy::{DocumentScope, ProductGroupAccessPolicy, name_for_rules};

const COMPLIANCE_RESULT: &str = "complianceResult";
pub(super) const LINT_RESULT: &str = "lintResult";
const PRODUCT_GROUP_DATA: &str = "productGroupData";

/// The lists of notes in a passport: the member that holds each, and its name there.
const NOTES: &[(&str, &str)] = &[
    (COMPLIANCE_RESULT, "violations"),
    (COMPLIANCE_RESULT, "warnings"),
    (LINT_RESULT, "findings"),
];

/// Take out the hashes over data that a view for `classes` does not show in full.
pub(super) fn drop_input_hashes(document: &mut Value, classes: DisclosureSet) {
    let Some(result) = document
        .get_mut(COMPLIANCE_RESULT)
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    result.remove("inputHash");
    if !classes.contains(Disclosure::Conformity)
        && let Some(receipt) = result.get_mut("receipt").and_then(Value::as_object_mut)
    {
        receipt.remove("inputHash");
    }
}

/// Keep the notes that `keep` allows.
///
/// It is given the member that holds the note, and the steps from `productGroupData` to the field
/// the note is about, none for a note about no single field. A list that ends up empty goes too, because a passport never writes an empty one: left behind, it would
/// say that a note was taken out.
pub(super) fn retain_notes(document: &mut Value, keep: impl Fn(&str, &[String]) -> bool) {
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

/// The steps from `productGroupData` to the field a note names.
///
/// A note names it as a JSON pointer, a dotted path or a bare name, from the root of the product
/// data or of the passport. In a pointer every step counts, because a property may have an empty
/// name: `/` names that one, and only an empty `field` names none.
fn field_of(note: &Value) -> Vec<String> {
    let field = note.get("field").and_then(Value::as_str).unwrap_or("");
    let pointer = field.strip_prefix('/');
    let mut steps: Vec<String> = pointer
        .unwrap_or(field)
        .split('/')
        .flat_map(|step| step.split('.'))
        .filter(|step| pointer.is_some() || !step.is_empty())
        .map(|step| step.replace("~1", "/").replace("~0", "~"))
        .collect();
    if steps.first().is_some_and(|step| step == PRODUCT_GROUP_DATA) {
        steps.remove(0);
    }
    steps
}

/// Whether a view for `classes` shows the field that `steps` lead to in `data`, the product data the
/// note was written about. A note about no single field has no steps, and everybody may see it.
///
/// This is the walk the filter makes, on the way to one field: every key has to be visible, a
/// place in a list has no class, and a text in several languages is one value, so a note about
/// one of its languages goes where the text goes.
pub(super) fn may_see_noted_field(
    policy: &ProductGroupAccessPolicy,
    classes: DisclosureSet,
    data: &ProductData<'_>,
    steps: &[String],
) -> bool {
    let mut keys = vec![PRODUCT_GROUP_DATA];
    if !steps.is_empty()
        && !(classes.contains(policy.disclosure_for_names(&keys, DocumentScope::Envelope))
            && data.may_see_members_meant(policy, classes, &steps.join(".")))
    {
        return false;
    }
    let names: Vec<_> = steps.iter().map(|step| name_for_rules(step)).collect();
    let mut position: Vec<Option<&str>> = Vec::new();
    let mut here = Some(data.value);
    for (step, name) in steps.iter().zip(&names) {
        if here.is_some_and(|value| policy.is_language_map(&position, value)) {
            return true;
        }
        let place = step.parse::<usize>().ok();
        if let (Some(Value::Array(items)), Some(place)) = (here, place) {
            position.push(None);
            here = items.get(place);
            continue;
        }
        keys.push(name);
        if !classes.contains(policy.disclosure_for_names(&keys, DocumentScope::ProductGroupData)) {
            return false;
        }
        // Where the data does not say, a number can be a key or a place in a list. It was held to
        // the class of the key, and what follows it is classified as in a list.
        if place.is_some() && !here.is_some_and(Value::is_object) {
            keys.pop();
        }
        position.push(Some(step));
        here = here.and_then(|value| value.get(step));
    }
    true
}

/// `document`, a whole passport, for one text that readers of every kind will hold.
///
/// Such a text, a credential for example, is made once and shown to readers who are not known
/// yet. It keeps none of the passport's signatures ([`PASSPORT_PROOF_FIELDS`]), because each
/// one contains the whole text it signs, hidden fields included. It keeps no hash over the
/// product data, no `lintResult`, no field of the product data that `policy` does not classify,
/// and a note only where everybody who sees the note may see its field.
/// [`redact_passport`](super::redact_passport) does the same for one set of classes.
#[must_use]
pub fn without_revealing_details(document: &Value, policy: &ProductGroupAccessPolicy) -> Value {
    let data = ProductData::new(document.get(PRODUCT_GROUP_DATA).unwrap_or(&Value::Null));
    let mut document = document.clone();
    if let Some(members) = document.as_object_mut() {
        for proof in PASSPORT_PROOF_FIELDS {
            members.remove(*proof);
        }
        members.remove(LINT_RESULT);
        if let Some(Value::Object(statements)) = members.get_mut(PERSONAL_DATA) {
            statements.retain(|field, _| {
                data.members_meant(field)
                    .all(|key| policy.accounts_for(key))
            });
        }
        if let Some(Value::Object(payload)) = members.get_mut(PRODUCT_GROUP_DATA) {
            payload.retain(|key, _| policy.accounts_for(key));
        }
    }
    drop_input_hashes(&mut document, DisclosureSet::PUBLIC);
    retain_notes(&mut document, |holder, steps| {
        let class = policy.disclosure_for_path(&[holder], DocumentScope::Envelope);
        [
            Audience::Public,
            Audience::LegitimateInterest,
            Audience::Authority,
        ]
        .into_iter()
        .map(Audience::disclosure_set)
        .filter(|classes| classes.contains(class))
        .all(|classes| may_see_noted_field(policy, classes, &data, steps))
    });
    document
}
