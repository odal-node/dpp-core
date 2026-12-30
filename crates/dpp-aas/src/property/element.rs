//! Builders for AAS property elements.

use chrono::{DateTime, NaiveDate, Utc};
use dpp_domain::LocalizedText;

use crate::builder::AasError;
use crate::model::{
    AasCollection, AasDataType, AasLangString, AasMultiLanguageProperty, AasProperty, AasSemId,
    AasSubmodelElement,
};

/// The serde wire string for `value` — factors out the
/// `serde_json::to_value(...).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()`
/// idiom repeated across the product group builders to read an enum's serde-rename
/// tag as a `String` for embedding in an AAS property.
pub fn enum_wire_str<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// [`enum_wire_str`] for an `Option<T>` — `None` in, `None` out; a `Some(v)`
/// that fails to serialize to a JSON string also yields `None` (matches the
/// `if let Some(v) = ... && let Some(s) = serde_json::to_value(v)...` guards
/// this replaces).
pub fn opt_enum_wire_str<T: serde::Serialize>(value: &Option<T>) -> Option<String> {
    let v = value.as_ref()?;
    serde_json::to_value(v).ok()?.as_str().map(String::from)
}

/// The `svhc_{index}` collection shape shared by every product group that reports
/// SVHC declarations: `casNumber`/`substanceName`/`concentrationPct` plus an
/// optional `locationInProduct`. Returned as a bare [`AasCollection`] (not yet
/// wrapped in [`AasSubmodelElement::SubmodelElementCollection`]) so a caller
/// needing an extra per-substance field (e.g. textile's `scipNotificationId`)
/// can push it onto `.value` before wrapping.
pub fn svhc_substance_element(
    index: usize,
    cas_number: &str,
    substance_name: &str,
    concentration_pct: f64,
    location_in_product: Option<&str>,
) -> AasCollection {
    let mut elems = vec![
        string_property("casNumber", cas_number, None),
        string_property("substanceName", substance_name, None),
        double_property("concentrationPct", concentration_pct, None),
    ];
    if let Some(loc) = location_in_product {
        elems.push(string_property("locationInProduct", loc, None));
    }
    AasCollection {
        id_short: format!("svhc_{index}"),
        value: elems,
        semantic_id: None,
    }
}

/// Create a string `Property` element.
pub fn string_property(
    id_short: &str,
    value: &str,
    semantic_id: Option<&str>,
) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::String,
        value: value.into(),
        semantic_id: semantic_id.map(AasSemId::external),
    })
}

/// The most characters IDTA AAS Part 1 allows the `text` of a `LangStringTextType`.
pub const MAX_LANG_STRING_TEXT_CHARS: usize = 1023;

/// Create a `MultiLanguageProperty` element from a text keyed by language: one
/// `LangStringTextType` for each entry, in the order of the tags, the tag as the language.
///
/// # Errors
///
/// [`AasError::LanguageTextTooLong`] for an entry whose text is longer than
/// [`MAX_LANG_STRING_TEXT_CHARS`] characters. Such a text is refused, never cut to fit.
pub fn multi_language_property(
    id_short: &str,
    text: &LocalizedText,
    semantic_id: Option<&str>,
) -> Result<AasSubmodelElement, AasError> {
    let value = text
        .iter()
        .map(|(language, text)| {
            let length = text.chars().count();
            if length > MAX_LANG_STRING_TEXT_CHARS {
                return Err(AasError::LanguageTextTooLong {
                    id_short: id_short.to_owned(),
                    language: language.to_owned(),
                    length,
                });
            }
            Ok(AasLangString {
                language: language.to_owned(),
                text: text.to_owned(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(AasSubmodelElement::MultiLanguageProperty(
        AasMultiLanguageProperty {
            id_short: id_short.into(),
            value,
            semantic_id: semantic_id.map(AasSemId::external),
        },
    ))
}

/// Create a double (float) `Property` element.
pub fn double_property(
    id_short: &str,
    value: f64,
    semantic_id: Option<&str>,
) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::Double,
        value: value.to_string(),
        semantic_id: semantic_id.map(AasSemId::external),
    })
}

/// Create an integer `Property` element.
pub fn integer_property(
    id_short: &str,
    value: i64,
    semantic_id: Option<&str>,
) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::Integer,
        value: value.to_string(),
        semantic_id: semantic_id.map(AasSemId::external),
    })
}

/// Create a `Property` element that holds a calendar date.
pub(crate) fn date_property(id_short: &str, value: NaiveDate) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::Date,
        value: value.to_string(),
        semantic_id: None,
    })
}

/// Create a `Property` element that holds an instant.
pub(crate) fn date_time_property(id_short: &str, value: DateTime<Utc>) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::DateTime,
        value: value.to_rfc3339(),
        semantic_id: None,
    })
}

/// Create a boolean `Property` element.
pub fn boolean_property(
    id_short: &str,
    value: bool,
    semantic_id: Option<&str>,
) -> AasSubmodelElement {
    AasSubmodelElement::Property(AasProperty {
        id_short: id_short.into(),
        value_type: AasDataType::Boolean,
        value: value.to_string(),
        semantic_id: semantic_id.map(AasSemId::external),
    })
}
