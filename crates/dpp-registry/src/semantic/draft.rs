//! [`Draft`] — the builder that collects one projection's documents and omissions.

use std::collections::BTreeMap;

use dpp_domain::{DocumentList, DocumentReference, LocalizedText};
use serde_json::{Map, Value};

use super::{AccessLevel, BatteryProjection, Omitted, Subgroup, values};

/// The documents and omissions of one projection while it is being built.
///
/// Every element either lands in a document or is recorded as omitted with its
/// reason. Nothing is dropped silently, which is what lets a caller see what the
/// projection did not say.
pub(super) struct Draft {
    documents: BTreeMap<AccessLevel, Map<String, Value>>,
    omitted: Vec<Omitted>,
}

impl Draft {
    pub(super) fn new() -> Self {
        Self {
            documents: AccessLevel::ALL
                .into_iter()
                .map(|level| (level, Map::new()))
                .collect(),
            omitted: Vec::new(),
        }
    }

    /// Emit `value` as `element` of the `level` document.
    pub(super) fn emit(&mut self, level: AccessLevel, element: &'static str, value: Value) {
        self.documents
            .entry(level)
            .or_default()
            .insert(element.to_owned(), value);
    }

    /// Emit `value` as `element` of the `level` document, or record the omission
    /// with `reason` when there is no value to emit.
    pub(super) fn put(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        value: Option<Value>,
        reason: &'static str,
    ) {
        match value {
            Some(value) => self.emit(level, element, value),
            None => self.omit(level, element, reason),
        }
    }

    /// Emit a document reference as the model's `relatedResource`, or record the omission
    /// when the passport holds no typed reference for it.
    pub(super) fn put_document(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        document: Option<&DocumentReference>,
    ) {
        self.put(
            level,
            element,
            document.map(values::related_resource),
            values::NO_TYPED_RESOURCE,
        );
    }

    /// Emit a list of document references as the model's `relatedResource`, or record the
    /// omission when the passport holds none, or holds several.
    ///
    /// The model's element holds **one** resource, so a list of several has no honest
    /// projection: choosing one would state a value the passport gave no preference for, and
    /// dropping the rest would be silent. The element is left out, with that reason, and the
    /// passport still carries every reference.
    pub(super) fn put_documents(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        documents: Option<&DocumentList>,
    ) {
        match documents.map(DocumentList::as_slice) {
            Some([only]) => self.put_document(level, element, Some(only)),
            Some([_, _, ..]) => self.omit(level, element, values::SEVERAL_RESOURCES),
            _ => self.omit(level, element, values::NO_TYPED_RESOURCE),
        }
    }

    /// Emit a text keyed by language as the model's language map, or record the omission: with
    /// [`values::PLAIN_TEXT_HAS_NO_LANGUAGE`] when only a plain text with no language is
    /// recorded, and with `reason` when the passport states neither.
    pub(super) fn put_text(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        text: Option<&LocalizedText>,
        plain_text_recorded: bool,
        reason: &'static str,
    ) {
        let reason = if plain_text_recorded {
            values::PLAIN_TEXT_HAS_NO_LANGUAGE
        } else {
            reason
        };
        self.put(level, element, text.map(values::language_keyed), reason);
    }

    /// Emit a measured quantity as the model's `unitValue` in `notation`, or record the
    /// omission: with `reason` when no value is recorded, and as not a finite number
    /// when one is recorded but cannot be a number in the model.
    pub(super) fn put_unit(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        notation: &str,
        value: Option<f64>,
        reason: &'static str,
    ) {
        match value {
            None => self.omit(level, element, reason),
            Some(value) => match values::unit(notation, value) {
                Some(pair) => self.emit(level, element, pair),
                None => self.omit(level, element, values::NOT_FINITE),
            },
        }
    }

    /// Emit a count of cycles, or record the omission: with `reason` when none is
    /// recorded, and as zero when the model, whose integer has a minimum of 1, cannot
    /// hold it.
    pub(super) fn put_cycles(
        &mut self,
        level: AccessLevel,
        element: &'static str,
        cycles: Option<u32>,
        reason: &'static str,
    ) {
        match cycles {
            None => self.omit(level, element, reason),
            Some(0) => self.omit(level, element, values::ZERO_CYCLES),
            Some(cycles) => self.emit(level, element, Value::from(cycles)),
        }
    }

    /// Record that `element` is not in the `level` document, and why.
    pub(super) fn omit(&mut self, level: AccessLevel, element: &'static str, reason: &'static str) {
        self.omitted.push(Omitted {
            element,
            level,
            reason,
        });
    }

    pub(super) fn finish(self, subgroup: Subgroup) -> BatteryProjection {
        BatteryProjection {
            subgroup,
            documents: self
                .documents
                .into_iter()
                .map(|(level, object)| (level, Value::Object(object)))
                .collect(),
            omitted: self.omitted,
        }
    }
}
