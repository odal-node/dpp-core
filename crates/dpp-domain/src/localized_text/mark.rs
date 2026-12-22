//! [`marks_language_map`]: how a JSON Schema says that a value is a text keyed by language.

use serde_json::{Map, Value};

use super::LanguageMapMarkError;

/// The annotation, `"x-multilingual": true`, on the property that holds the map.
const LANGUAGE_MAP_MARK: &str = "x-multilingual";

/// Keywords that would give the marked value members, items or another definition.
const DESCRIBES_MEMBERS: &[&str] = &[
    "properties",
    "items",
    "$ref",
    "allOf",
    "anyOf",
    "oneOf",
    "if",
    "then",
    "else",
];

/// Whether the JSON Schema `node` marks its position as a language map, the JSON form of
/// [`LocalizedText`](super::LocalizedText).
///
/// The keys of such a map are chosen by the document and are not fields, so every reader of a
/// schema has to treat the position as one value. They all ask here, so that no two can read one
/// mark differently.
///
/// # Errors
///
/// [`LanguageMapMarkError`] when the mark is not `true`, or when the node also describes members:
/// the position would then be a map and an object at once, and neither reading is safe.
pub fn marks_language_map(node: &Map<String, Value>) -> Result<bool, LanguageMapMarkError> {
    let Some(mark) = node.get(LANGUAGE_MAP_MARK) else {
        return Ok(false);
    };
    if mark != &Value::Bool(true) {
        return Err(LanguageMapMarkError::NotTrue);
    }
    match DESCRIBES_MEMBERS
        .iter()
        .find(|key| node.contains_key(**key))
    {
        Some(keyword) => Err(LanguageMapMarkError::HasMembers(keyword)),
        None => Ok(true),
    }
}
