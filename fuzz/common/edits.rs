//! Changes the fuzzer makes to a JSON document that starts out valid. A target includes this
//! file as a module; it is no target itself.

use arbitrary::Arbitrary;
use serde_json::{Value, json};

#[derive(Arbitrary, Debug)]
pub struct Edit {
    place: u16,
    change: Change,
}

#[derive(Arbitrary, Debug)]
enum Change {
    Text(String),
    /// The text that is there, this many times over.
    Repeat(u16),
    Number(f64),
    Whole(i64),
    Bool(bool),
    EmptyList,
    /// The first entry of a list again, at its end.
    Again,
    /// The first member of an object, under another name.
    Rename(String),
    Remove(u8),
}

/// Applies the first few of `edits`, each at the place it names in what the ones before left.
pub fn apply(document: &mut Value, edits: &[Edit]) {
    for edit in edits.iter().take(8) {
        let mut place = usize::from(edit.place) % count(document);
        if let Some(target) = at(document, &mut place) {
            change(target, &edit.change);
        }
    }
}

fn change(target: &mut Value, change: &Change) {
    match (change, target) {
        (Change::Text(text), target) => *target = json!(text),
        // Once for each text: a text repeated again and again outgrows the memory.
        (Change::Repeat(times), Value::String(text)) if text.len() < 512 => {
            *text = text.repeat(usize::from(*times % 512));
        }
        (Change::Number(number), target) => *target = json!(number),
        (Change::Whole(number), target) => *target = json!(number),
        (Change::Bool(answer), target) => *target = json!(answer),
        (Change::EmptyList, target) => *target = json!([]),
        (Change::Again, Value::Array(items)) => items.extend(items.first().cloned()),
        (Change::Rename(name), Value::Object(map)) => {
            if let Some(first) = map.keys().next().cloned()
                && let Some(value) = map.remove(&first)
            {
                map.insert(name.clone(), value);
            }
        }
        (Change::Remove(n), Value::Object(map)) => {
            let n = usize::from(*n) % map.len().max(1);
            if let Some(name) = map.keys().nth(n).cloned() {
                map.remove(&name);
            }
        }
        _ => {}
    }
}

fn count(value: &Value) -> usize {
    1 + match value {
        Value::Object(map) => map.values().map(count).sum(),
        Value::Array(items) => items.iter().map(count).sum(),
        _ => 0,
    }
}

/// The value at `place` in a walk of the whole document, parents before children.
fn at<'a>(value: &'a mut Value, place: &mut usize) -> Option<&'a mut Value> {
    if *place == 0 {
        return Some(value);
    }
    *place -= 1;
    match value {
        Value::Object(map) => map.values_mut().find_map(|child| at(child, place)),
        Value::Array(items) => items.iter_mut().find_map(|child| at(child, place)),
        _ => None,
    }
}
