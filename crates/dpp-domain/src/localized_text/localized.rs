//! [`LocalizedText`] — one text, stated in one or more languages.

use std::collections::BTreeMap;

use dpp_rules::common::language::canonical_language_tag;
use serde::{Deserialize, Serialize};

use super::LocalizedTextError;

/// A text keyed by language: a map from a language tag to the text in that language.
///
/// The tag is a two-letter ISO 639-1 language and a two-letter ISO 3166-1 country, joined by a
/// hyphen (`en-IE`), checked by [`canonical_language_tag`]. Letter case is not significant on
/// the way in and the tag is **stored in canonical case**, so `EN-ie` is read as `en-IE`; two
/// keys that are one tag in different case are refused, not merged, because one of the two
/// texts would be lost. A tag with no country (`en`), with a script or a variant, or that no
/// registry assigns is refused.
///
/// The text of an entry is kept as written. It is never empty and never only whitespace, and
/// the map holds **at least one entry**: a text in no language states nothing.
///
/// Written as the European Commission's semantic model has it, a JSON object from tag to
/// text (`{"en-IE": "None recorded"}`). That object is also a JSON-LD language map. The
/// entries are written in the order of their tags, so the same value is written the same way
/// twice.
///
/// Valid by construction and valid on read: [`LocalizedText::new`] and deserialisation run the
/// same checks.
///
/// Which languages a market asks for, and whether the texts of one passport agree with each
/// other, are not decided here. This type holds what the operator stated, one entry for each
/// language it stated.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, String>",
    into = "BTreeMap<String, String>"
)]
pub struct LocalizedText(BTreeMap<String, String>);

impl LocalizedText {
    /// Build the text from its entries, a language tag and the text in that language.
    ///
    /// # Errors
    ///
    /// [`LocalizedTextError`], naming the first entry that fails: [`Empty`](LocalizedTextError::Empty)
    /// for no entry, [`Tag`](LocalizedTextError::Tag) for a key that is not a language tag,
    /// [`RepeatedTag`](LocalizedTextError::RepeatedTag) for one tag stated twice, and
    /// [`BlankText`](LocalizedTextError::BlankText) for a text that says nothing.
    pub fn new<I, K, V>(entries: I) -> Result<Self, LocalizedTextError>
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: Into<String>,
    {
        let mut by_tag = BTreeMap::new();
        for (tag, text) in entries {
            let tag = tag.as_ref();
            let canonical =
                canonical_language_tag(tag).map_err(|reason| LocalizedTextError::Tag {
                    tag: tag.to_owned(),
                    reason,
                })?;
            let text = text.into();
            if text.trim().is_empty() {
                return Err(LocalizedTextError::BlankText { tag: canonical });
            }
            if by_tag.insert(canonical.clone(), text).is_some() {
                return Err(LocalizedTextError::RepeatedTag { tag: canonical });
            }
        }
        if by_tag.is_empty() {
            return Err(LocalizedTextError::Empty);
        }
        Ok(Self(by_tag))
    }

    /// The entries, a tag in canonical case and its text, in the order of the tags.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(tag, text)| (tag.as_str(), text.as_str()))
    }

    /// The text in `tag`, where one was stated. The tag is read without regard to letter
    /// case, and a value that is not a language tag finds nothing.
    #[must_use]
    pub fn get(&self, tag: &str) -> Option<&str> {
        let canonical = canonical_language_tag(tag).ok()?;
        self.0.get(&canonical).map(String::as_str)
    }
}

impl TryFrom<BTreeMap<String, String>> for LocalizedText {
    type Error = LocalizedTextError;

    fn try_from(entries: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        Self::new(entries)
    }
}

impl From<LocalizedText> for BTreeMap<String, String> {
    fn from(text: LocalizedText) -> Self {
        text.0
    }
}
